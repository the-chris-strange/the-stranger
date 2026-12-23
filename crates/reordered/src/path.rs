//! Document paths and the patterns that select them.

use crate::Error;
use crate::options::PathPattern;
use crate::value::write_json_string;

/// One step from a document's root to a nested value.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PathSegment {
    /// The original position of an array element.
    Index(usize),
    Key(String),
}

/// A validated pattern, ready to test against many paths.
#[derive(Debug)]
pub struct PathMatcher(Kind);

#[derive(Debug)]
enum Kind {
    Glob(Vec<Token>),
    Regex(regress::Regex),
}

#[derive(Debug, PartialEq)]
enum Token {
    /// `None` matches any index.
    Index(Option<String>),
    /// Literal text between `*` wildcards.
    Key(Vec<String>),
    /// `**`, zero or more segments.
    Span,
}

impl PathMatcher {
    /// Validate a pattern.
    pub fn new(pattern: &PathPattern) -> Result<Self, Error> {
        match pattern {
            PathPattern::Glob(glob) => tokenize(glob).map(Kind::Glob),
            PathPattern::Regex { source, flags } => compile_regex(source, flags).map(Kind::Regex),
        }
        .map(Self)
    }

    /// Whether the pattern selects this path. Globs match complete paths.
    pub fn matches(&self, path: &[PathSegment]) -> bool {
        match &self.0 {
            Kind::Glob(tokens) => glob_matches(tokens, path),
            Kind::Regex(regex) => regex.find(&regex_path(path)).is_some(),
        }
    }
}

fn compile_regex(source: &str, flags: &str) -> Result<regress::Regex, Error> {
    let invalid = |message: String| Error::InvalidPathPattern {
        message,
        pattern: format!("/{source}/{flags}"),
    };
    for (index, flag) in flags.char_indices() {
        if !"dgimsuvy".contains(flag) || flags[..index].contains(flag) {
            return Err(invalid(format!("invalid flags `{flags}`")));
        }
    }
    if flags.contains('u') && flags.contains('v') {
        return Err(invalid(format!("invalid flags `{flags}`")));
    }
    // These only affect repeated searches and capture indices, not whether a path matches.
    let flags: String = flags
        .chars()
        .filter(|flag| !"dgy".contains(*flag))
        .collect();
    regress::Regex::with_flags(source, flags.as_str()).map_err(|error| invalid(error.to_string()))
}

fn tokenize(pattern: &str) -> Result<Vec<Token>, Error> {
    let invalid = |message: &str| Error::InvalidPathPattern {
        message: message.to_owned(),
        pattern: pattern.to_owned(),
    };
    let mut tokens = Vec::new();
    let mut rest = pattern;
    while !rest.is_empty() {
        rest = rest.strip_prefix('.').unwrap_or(rest);
        if let Some(bracketed) = rest.strip_prefix('[') {
            let (index, after) = bracketed
                .split_once(']')
                .ok_or_else(|| invalid("unclosed `[`"))?;
            if index.is_empty() || index.contains('[') {
                return Err(invalid("expected an index or `*` inside `[]`"));
            }
            tokens.push(Token::Index((index != "*").then(|| index.to_owned())));
            rest = after;
        } else {
            let end = rest.find(['.', '[', ']']).unwrap_or(rest.len());
            if end == 0 {
                return Err(invalid("expected a property name"));
            }
            let (key, after) = rest.split_at(end);
            tokens.push(if key == "**" {
                Token::Span
            } else {
                Token::Key(key.split('*').map(str::to_owned).collect())
            });
            rest = after;
        }
    }
    Ok(tokens)
}

/// Match token by token, tracking which path positions each prefix of the pattern can reach.
fn glob_matches(tokens: &[Token], path: &[PathSegment]) -> bool {
    let mut reachable = vec![false; path.len() + 1];
    reachable[0] = true;
    for token in tokens {
        if *token == Token::Span {
            let first = reachable.iter().position(|reached| *reached);
            for (position, reached) in reachable.iter_mut().enumerate() {
                *reached = first.is_some_and(|first| position >= first);
            }
            continue;
        }
        for position in (0..path.len()).rev() {
            reachable[position + 1] =
                reachable[position] && segment_matches(token, &path[position]);
        }
        reachable[0] = false;
    }
    reachable[path.len()]
}

fn segment_matches(token: &Token, segment: &PathSegment) -> bool {
    match (token, segment) {
        (Token::Index(None), PathSegment::Index(_)) => true,
        (Token::Index(Some(expected)), PathSegment::Index(index)) => *expected == index.to_string(),
        (Token::Key(literals), PathSegment::Key(key)) => wildcard_matches(literals, key),
        _ => false,
    }
}

/// Whether `text` is the literals in order with anything between them.
fn wildcard_matches(literals: &[String], text: &str) -> bool {
    let [first, middle @ .., last] = literals else {
        return literals.first().is_some_and(|only| only == text);
    };
    let Some(mut rest) = text.strip_prefix(first.as_str()) else {
        return false;
    };
    for literal in middle {
        let Some(found) = rest.find(literal.as_str()) else {
            return false;
        };
        rest = &rest[found + literal.len()..];
    }
    rest.ends_with(last.as_str())
}

/// Write a path as ESLint does: dots before identifiers, and JSON strings in brackets otherwise.
fn regex_path(path: &[PathSegment]) -> String {
    let mut text = String::new();
    for segment in path {
        match segment {
            PathSegment::Index(index) => text.push_str(&format!("[{index}]")),
            PathSegment::Key(key) if is_identifier(key) => {
                if !text.is_empty() {
                    text.push('.');
                }
                text.push_str(key);
            }
            PathSegment::Key(key) => {
                text.push('[');
                write_json_string(&mut text, key);
                text.push(']');
            }
        }
    }
    text
}

/// The equivalent of JavaScript's `/^[$a-z_][\w$]*$/iu`, whose case folding admits two extra letters.
fn is_identifier(key: &str) -> bool {
    let start =
        |c: char| c.is_ascii_alphabetic() || matches!(c, '$' | '_' | '\u{17f}' | '\u{212a}');
    let mut chars = key.chars();
    chars.next().is_some_and(start) && chars.all(|c| start(c) || c.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn glob(pattern: &str) -> Result<PathMatcher, Error> {
        PathMatcher::new(&pattern.into())
    }

    #[test]
    fn rejects_malformed_patterns() {
        for pattern in ["a.", "a..b", "a[", "a[]", "a]", "a[[0]]", "."] {
            assert!(glob(pattern).is_err(), "{pattern}");
        }
        for (source, flags) in [("(", ""), ("a", "x"), ("a", "ii"), ("a", "uv")] {
            let pattern = PathPattern::Regex {
                source: source.into(),
                flags: flags.into(),
            };
            assert!(PathMatcher::new(&pattern).is_err(), "/{source}/{flags}");
        }
    }

    #[test]
    fn wildcards_do_not_reuse_text() {
        let matches = |pattern: &str, key: &str| {
            glob(pattern)
                .unwrap()
                .matches(&[PathSegment::Key(key.into())])
        };
        assert!(matches("a*a", "aa"));
        assert!(!matches("a*a", "a"));
        assert!(matches("*-*-x", "a-b-c-x"));
        assert!(!matches("*-*-x", "a-x"));
        assert!(matches("tsconfig*", "tsconfig"));
    }

    #[test]
    fn many_spans_stay_fast() {
        let path = vec![PathSegment::Key("a".into()); 200];
        let pattern = format!("{}b", "**.a.".repeat(60));
        assert!(!glob(&pattern).unwrap().matches(&path));
    }
}
