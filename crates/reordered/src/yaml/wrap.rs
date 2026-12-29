//! Wrapping long strings at a width.
//!
//! Lines break where the `yaml` npm package breaks them, so that both versions of the library
//! agree. It measures nesting as two spaces a level whatever the document uses, does not count
//! the indentation of the line a string starts on, and leaves a string alone when its text fits
//! on a line of its own.

use yaml_edit::SyntaxKind;

use super::{SyntaxNode, is_flow};

/// The narrowest a string is wrapped to when nesting leaves little room.
const MIN_CONTENT_WIDTH: usize = 20;

/// Rewrap every plain, quoted and folded string that is not a key.
pub(super) fn wrap(root: &SyntaxNode, width: usize) -> String {
    let source = root.text().to_string();
    let newline = super::newline(&source);
    let mut out = String::with_capacity(source.len());
    let mut written = 0;
    for node in root.descendants() {
        if node.kind() != SyntaxKind::SCALAR {
            continue;
        }
        let Some(edit) = rewrap(&node, &source, width) else {
            continue;
        };
        out.push_str(&source[written..edit.start]);
        out.push_str(&edit.text.replace('\n', newline));
        written = edit.end;
    }
    out.push_str(&source[written..]);
    out
}

struct Edit {
    end: usize,
    start: usize,
    text: String,
}

fn rewrap(node: &SyntaxNode, source: &str, width: usize) -> Option<Edit> {
    let place = Place::read(node, source)?;
    let start: usize = node.text_range().start().into();
    let end: usize = node.text_range().end().into();
    let written = &source[start..end];
    let step = (width + 1)
        .saturating_sub(place.measured_indent)
        .max(MIN_CONTENT_WIDTH.min(width) + 1);
    let mut limits = Limits {
        first: width.saturating_sub(place.measured_indent),
        step,
    };
    if written.starts_with('|') {
        return None;
    }
    if written.starts_with('>') {
        let text = folded(&written.replace("\r\n", "\n"), &place, &limits)?;
        return Some(Edit { end, start, text });
    }

    let written = written.trim_end();
    let end = start + written.len();
    let paragraphs = paragraphs(&written.replace("\r\n", "\n"))?;
    let fits = units(&join(&paragraphs, place.measured_indent)) <= step;
    let mut starts_on_new_line = false;
    if let Some(used) = place.used {
        starts_on_new_line = !fits
            && used + MIN_CONTENT_WIDTH.min(width).max(2) > width
            && !(place.is_in_flow && starts_with_marker(written));
        if !starts_on_new_line {
            limits.first = width.saturating_sub(used);
        }
    }
    let text = if fits {
        join(&paragraphs, place.indent)
    } else {
        let style = Style {
            is_escaped: written.starts_with('"'),
            is_in_flow: place.is_in_flow,
        };
        let folded: Option<Vec<String>> = paragraphs
            .iter()
            .enumerate()
            .map(|(index, paragraph)| {
                let lines = fold(paragraph, limits.at(index), step, &style)?;
                Some(lines.join(&format!("\n{}", " ".repeat(place.indent))))
            })
            .collect();
        join(&folded?, place.indent)
    };

    let is_on_new_line = source[place.gap..start].contains('\n');
    let (start, gap) = if place.has_comment || !starts_on_new_line && !is_on_new_line {
        (start, String::new())
    } else if starts_on_new_line {
        (place.gap, format!("\n{}", " ".repeat(place.indent)))
    } else {
        (place.gap, " ".to_owned())
    };
    Some(Edit {
        end,
        start,
        text: gap + &text,
    })
}

/// How many characters fit on a line.
struct Limits {
    /// The first line of the string.
    first: usize,
    /// One more than fit on each other line.
    step: usize,
}

impl Limits {
    fn at(&self, paragraph: usize) -> usize {
        if paragraph == 0 {
            self.first
        } else {
            self.step - 1
        }
    }
}

/// What a string's syntax means for breaking it.
#[derive(Default)]
struct Style {
    /// Double-quoted text can be broken without a space, by escaping the line break.
    is_escaped: bool,
    is_in_flow: bool,
}

/// Where a string sits in its document.
struct Place {
    /// Where the whitespace before the string starts.
    gap: usize,
    /// Whether a comment separates the string from its key or dash.
    has_comment: bool,
    is_in_flow: bool,
    /// The indentation to write continuation lines with.
    indent: usize,
    /// The indentation to measure lines with.
    measured_indent: usize,
    /// What the key, anchor and tag take up on the string's first line.
    used: Option<usize>,
}

impl Place {
    /// `None` for keys, and for strings that are a whole document.
    fn read(node: &SyntaxNode, source: &str) -> Option<Self> {
        let start: usize = node.text_range().start().into();
        let mut entry = None;
        let mut flow_depth = 0;
        let mut block_depth = 0;
        let mut column = None;
        for ancestor in node.ancestors().skip(1) {
            match ancestor.kind() {
                SyntaxKind::KEY => return None,
                SyntaxKind::MAPPING_ENTRY | SyntaxKind::SEQUENCE_ENTRY => {
                    if ancestor.parent().is_some_and(|parent| is_flow(&parent)) {
                        flow_depth += 1;
                    } else {
                        block_depth += 1;
                        let start: usize = ancestor.text_range().start().into();
                        let line = source[..start].rfind('\n').map_or(0, |newline| newline + 1);
                        let before = source[line..start].trim_start_matches('\u{feff}');
                        column.get_or_insert(before.chars().count());
                    }
                    entry.get_or_insert(ancestor);
                }
                _ => {}
            }
        }
        let entry = entry?;

        let mut gap: usize = entry.text_range().start().into();
        let mut has_comment = false;
        let mut used = None;
        let key = entry
            .children()
            .find(|child| child.kind() == SyntaxKind::KEY);
        let is_explicit = entry
            .first_token()
            .is_some_and(|token| token.kind() == SyntaxKind::QUESTION);
        if let Some(key) = &key
            && !is_explicit
        {
            // The colon and the space after it.
            used = Some(units(key.text().to_string().trim_end()) + 2);
        }
        let mut token = node.first_token().and_then(|token| token.prev_token());
        while let Some(current) = token {
            let range = current.text_range();
            let is_key = key
                .as_ref()
                .is_some_and(|key| range.start() < key.text_range().end());
            if is_key || range.start() < entry.text_range().start() {
                break;
            }
            match current.kind() {
                SyntaxKind::ANCHOR | SyntaxKind::TAG => {
                    used = Some(used.unwrap_or(0) + units(current.text()) + 1);
                }
                SyntaxKind::COMMENT => has_comment = true,
                _ => {}
            }
            if !current.text().trim().is_empty() {
                gap = gap.max(range.end().into());
            }
            token = current.prev_token();
        }
        debug_assert!(gap <= start);
        Some(Self {
            gap,
            has_comment,
            is_in_flow: flow_depth > 0,
            indent: column.unwrap_or_default() + 2 * (flow_depth + block_depth.min(1)),
            measured_indent: 2 * block_depth + 4 * flow_depth,
            used,
        })
    }
}

/// Undo a plain or quoted string's folding, keeping its quotes and escapes.
///
/// Each item after the first follows a line break that is part of the value. `None` means that a
/// blank line follows an escaped line break, which YAML parsers read differently.
fn paragraphs(written: &str) -> Option<Vec<String>> {
    let is_escaped = written.starts_with('"');
    let mut paragraphs: Vec<String> = Vec::new();
    let mut blank_lines = 0;
    let mut separator = "";
    let mut lines = written.split('\n').peekable();
    while let Some(line) = lines.next() {
        let mut line = line;
        if !paragraphs.is_empty() {
            line = line.trim_start_matches([' ', '\t']);
        }
        let mut next_separator = " ";
        if lines.peek().is_some() {
            let trimmed = line.trim_end_matches([' ', '\t']);
            let ends_in_escape = is_escaped && trailing_backslashes(trimmed) % 2 == 1;
            if ends_in_escape && trimmed.len() == line.len() {
                line = &line[..line.len() - 1];
                next_separator = "";
            } else {
                // An escaped space or tab is part of the value.
                line = &line[..trimmed.len() + usize::from(ends_in_escape)];
            }
            if line.is_empty() && !next_separator.is_empty() {
                if separator.is_empty() && !paragraphs.is_empty() {
                    return None;
                }
                blank_lines += 1;
                continue;
            }
        }
        match paragraphs.last_mut() {
            Some(paragraph) if blank_lines == 0 => {
                paragraph.push_str(separator);
                paragraph.push_str(line);
            }
            _ => {
                paragraphs.extend((1..blank_lines).map(|_| String::new()));
                paragraphs.push(line.to_owned());
            }
        }
        blank_lines = 0;
        separator = next_separator;
    }
    Some(paragraphs)
}

fn trailing_backslashes(text: &str) -> usize {
    text.len() - text.trim_end_matches('\\').len()
}

/// Write each line break in the value as a blank line.
fn join(paragraphs: &[String], indent: usize) -> String {
    let mut text = String::new();
    for (index, paragraph) in paragraphs.iter().enumerate() {
        if index > 0 {
            text.push('\n');
            if !paragraph.is_empty() {
                text.push('\n');
                text.push_str(&" ".repeat(indent));
            }
        }
        text.push_str(paragraph);
    }
    text
}

/// Rewrap a folded block scalar. Blank lines and lines indented further are not folded.
fn folded(written: &str, place: &Place, limits: &Limits) -> Option<String> {
    let (header, content) = written.split_once('\n')?;
    let has_indent = |line: &&str| !line.trim().is_empty();
    let first = content.split('\n').find(has_indent)?;
    let indent = &first[..first.len() - first.trim_start_matches(' ').len()];
    if header
        .split('#')
        .next()?
        .contains(|c: char| c.is_ascii_digit())
    {
        // The content starts with spaces of its own.
        return None;
    }

    let mut lines: Vec<String> = Vec::new();
    let mut is_folding = false;
    let mut length = 0;
    for line in content.split('\n') {
        length += 1 + place.measured_indent;
        let text = match line.strip_prefix(indent) {
            Some(text) if !text.is_empty() => text,
            _ if line.trim().is_empty() => {
                lines.push(line.to_owned());
                is_folding = false;
                continue;
            }
            _ => return None,
        };
        length += units(text);
        if text.starts_with([' ', '\t']) {
            lines.push(line.to_owned());
            is_folding = false;
        } else if is_folding && let Some(last) = lines.last_mut() {
            last.push(' ');
            last.push_str(text);
        } else {
            lines.push(line.to_owned());
            is_folding = true;
        }
    }
    let fits = length <= limits.step + 1 + place.measured_indent;
    let lines: Option<Vec<String>> = lines
        .iter()
        .enumerate()
        .map(|(index, line)| match line.strip_prefix(indent) {
            Some(text) if !fits && !text.is_empty() && !text.starts_with([' ', '\t']) => {
                let folds = fold(text, limits.at(index), limits.step, &Style::default())?;
                Some(format!("{indent}{}", folds.join(&format!("\n{indent}"))))
            }
            _ => Some(line.clone()),
        })
        .collect();
    Some(format!("{header}\n{}", lines?.join("\n")))
}

/// Break a line at single spaces, so that each part has at most `first`, then `step - 1`,
/// characters where the spacing allows.
///
/// `None` means that an escape sequence is wider than a line.
fn fold(text: &str, first: usize, step: usize, style: &Style) -> Option<Vec<String>> {
    let text: Vec<u16> = text.encode_utf16().collect();
    let is = |index: usize, expected: char| {
        text.get(index)
            .is_some_and(|&unit| u32::from(unit) == u32::from(expected))
    };
    let is_blank = |index: usize| is(index, ' ') || is(index, '\t');

    let starts_marker = |index: usize| {
        style.is_in_flow
            && starts_with_marker(&String::from_utf16_lossy(
                &text[index..text.len().min(index + 4)],
            ))
    };

    let mut lines = Vec::new();
    let mut line_start = 0;
    let mut limit = first;
    let mut space = None;
    // The escape sequence last passed, as its first and last positions.
    let mut escape: Option<(usize, usize)> = None;
    let mut index = 0;
    while index < text.len() {
        let started = index;
        if style.is_escaped && is(index, '\\') {
            index += match text
                .get(index + 1)
                .copied()
                .and_then(|unit| u8::try_from(unit).ok())
            {
                Some(b'x') => 3,
                Some(b'u') => 5,
                Some(b'U') => 9,
                _ => 1,
            };
            escape = Some((started, index));
        } else if is(index, ' ')
            && index > 0
            && !is_blank(index - 1)
            && index + 1 < text.len()
            && !is_blank(index + 1)
            && !starts_marker(index + 1)
        {
            space = Some(index);
        }
        if index >= limit {
            if let Some(space) = space.take() {
                lines.push(String::from_utf16_lossy(&text[line_start..space]));
                line_start = space + 1;
                limit = space + step;
            } else if style.is_escaped {
                while index > 0 && is_blank(index - 1) && index < text.len() {
                    index += 1;
                }
                let last = match escape {
                    Some((start, end)) if index <= end + 1 => start.checked_sub(1)?,
                    _ => index.checked_sub(2)?,
                };
                // Keep both halves of a surrogate pair on one line.
                let is_split = text
                    .get(last)
                    .is_some_and(|unit| (0xD800..0xDC00).contains(unit));
                let last = last + usize::from(is_split);
                if last < line_start {
                    return None;
                }
                lines.push(String::from_utf16_lossy(&text[line_start..=last]) + "\\");
                line_start = last + 1;
                limit = last + step;
            }
        }
        index += 1;
    }
    lines.push(String::from_utf16_lossy(
        &text[line_start.min(text.len())..],
    ));
    Some(lines)
}

/// Whether text starts with what ends a document at the top level. The parser also takes it for
/// that inside brackets.
fn starts_with_marker(text: &str) -> bool {
    let word = text.split([' ', '\t', '\n']).next();
    matches!(word, Some("---" | "..."))
}

/// The length that JavaScript gives a string.
fn units(text: &str) -> usize {
    text.encode_utf16().count()
}
