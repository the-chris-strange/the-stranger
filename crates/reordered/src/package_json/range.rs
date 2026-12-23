//! The lowest version an npm version range allows, as `minVersion` in node-semver finds it.

use std::cmp::Ordering;

/// JavaScript's largest safe integer, which node-semver limits version numbers to.
const MAX_NUMBER: u64 = (1 << 53) - 1;

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) struct Version {
    numbers: [u64; 3],
    prerelease: Prerelease,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct Prerelease(Vec<Identifier>);

// A number comes before text.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Identifier {
    Number(u128),
    Text(String),
}

impl Ord for Prerelease {
    fn cmp(&self, other: &Self) -> Ordering {
        // A release comes after its prereleases.
        let is_release = self.0.is_empty().cmp(&other.0.is_empty());
        is_release.then_with(|| self.0.cmp(&other.0))
    }
}

impl PartialOrd for Prerelease {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Operator {
    Equal,
    Greater,
    GreaterOrEqual,
    Less,
    LessOrEqual,
}

#[derive(Debug)]
struct Comparator(Operator, Version);

/// A version whose missing or `x` parts are `None`.
#[derive(Debug)]
struct Partial {
    has_extra_prefix: bool,
    major: Option<u64>,
    minor: Option<u64>,
    patch: Option<u64>,
    prerelease: Prerelease,
}

/// `None` when the range is malformed or nothing satisfies it.
pub(super) fn min_version(range: &str) -> Option<Version> {
    let sets: Vec<Vec<Comparator>> = range.split("||").map(parse_set).collect::<Option<_>>()?;
    let allows = |version: &Version| sets.iter().any(|set| satisfies(set, version));
    let zero = version(0, 0, 0);
    if allows(&zero) {
        return Some(zero);
    }
    let lowest_prerelease = before(0, 0, 0);
    if allows(&lowest_prerelease) {
        return Some(lowest_prerelease);
    }
    let lowest = sets.iter().filter_map(|set| {
        let bounds = set.iter().filter_map(|Comparator(operator, bound)| {
            let mut bound = bound.clone();
            match operator {
                Operator::Less | Operator::LessOrEqual => return None,
                Operator::Equal | Operator::GreaterOrEqual => {}
                Operator::Greater if bound.prerelease.0.is_empty() => bound.numbers[2] += 1,
                Operator::Greater => bound.prerelease.0.push(Identifier::Number(0)),
            }
            Some(bound)
        });
        bounds.max()
    });
    lowest.min().filter(allows)
}

fn satisfies(set: &[Comparator], version: &Version) -> bool {
    let is_within = set.iter().all(|Comparator(operator, bound)| {
        let ordering = version.cmp(bound);
        match operator {
            Operator::Equal => ordering.is_eq(),
            Operator::Greater => ordering.is_gt(),
            Operator::GreaterOrEqual => ordering.is_ge(),
            Operator::Less => ordering.is_lt(),
            Operator::LessOrEqual => ordering.is_le(),
        }
    });
    // A prerelease only satisfies a range that names a prerelease of the same version.
    let is_allowed = set.is_empty()
        || version.prerelease.0.is_empty()
        || set.iter().any(|Comparator(_, bound)| {
            !bound.prerelease.0.is_empty() && bound.numbers == version.numbers
        });
    is_within && is_allowed
}

/// Read comparators that must all hold. An empty list allows every release.
fn parse_set(text: &str) -> Option<Vec<Comparator>> {
    let text = join_operators(&strip_builds(text));
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut set = Vec::new();
    if let [from, "-", to] = words[..] {
        push_hyphen_range(&mut set, Partial::parse(from)?, Partial::parse(to)?)?;
    } else {
        for word in words {
            push_comparators(&mut set, word)?;
        }
    }
    if set
        .iter()
        .any(|Comparator(_, bound)| bound.numbers.iter().any(|&n| n > MAX_NUMBER))
    {
        return None;
    }
    let nothing = before(0, 0, 0);
    if set
        .iter()
        .any(|it| it.0 == Operator::Less && it.1 == nothing)
    {
        set = vec![Comparator(Operator::Less, nothing)];
    }
    Some(set)
}

/// Remove build metadata such as `+sha.1`, which does not affect ordering.
fn strip_builds(text: &str) -> String {
    let mut output = String::new();
    let mut rest = text;
    while let Some(plus) = rest.find('+') {
        let build = &rest[plus + 1..];
        let mut end = 0;
        loop {
            let identifier = build[end..]
                .find(|c| !is_identifier_char(c))
                .unwrap_or(build.len() - end);
            if identifier == 0 {
                // Drop the dot that led here, unless there was no identifier at all.
                end = end.saturating_sub(1);
                break;
            }
            end += identifier;
            if !build[end..].starts_with('.') {
                break;
            }
            end += 1;
        }
        output.push_str(&rest[..plus]);
        if end == 0 {
            output.push('+');
        }
        rest = &build[end..];
    }
    output.push_str(rest);
    output
}

/// Remove the spaces between operators and the versions they apply to.
fn join_operators(text: &str) -> String {
    let mut output = String::new();
    for word in text.split_whitespace() {
        if !output.is_empty() && !output.ends_with(['<', '>', '=', '~', '^']) {
            output.push(' ');
        }
        output.push_str(word);
    }
    output
}

fn push_hyphen_range(set: &mut Vec<Comparator>, from: Partial, to: Partial) -> Option<()> {
    if let Some(major) = from.major {
        let lower = from.lowest(major)?;
        set.push(Comparator(Operator::GreaterOrEqual, lower));
    }
    match (to.major, to.minor, to.patch) {
        (None, ..) => {}
        (Some(major), None, _) => set.push(Comparator(Operator::Less, before(major + 1, 0, 0))),
        (Some(major), Some(minor), None) => {
            set.push(Comparator(Operator::Less, before(major, minor + 1, 0)));
        }
        (Some(major), ..) => set.push(Comparator(Operator::LessOrEqual, to.lowest(major)?)),
    }
    Some(())
}

fn push_comparators(set: &mut Vec<Comparator>, word: &str) -> Option<()> {
    if let Some(rest) = word.strip_prefix('^') {
        let partial = Partial::parse(rest)?;
        let Some(major) = partial.major else {
            return Some(());
        };
        let upper = match (major, partial.minor, partial.patch) {
            (0, Some(0), Some(patch)) => before(0, 0, patch + 1),
            (0, Some(minor), _) => before(0, minor + 1, 0),
            _ => before(major + 1, 0, 0),
        };
        set.push(Comparator(
            Operator::GreaterOrEqual,
            partial.lowest_of_any(major),
        ));
        set.push(Comparator(Operator::Less, upper));
        return Some(());
    }
    if let Some(rest) = word.strip_prefix('~') {
        let partial = Partial::parse(rest.strip_prefix('>').unwrap_or(rest))?;
        let Some(major) = partial.major else {
            return Some(());
        };
        let upper = match partial.minor {
            Some(minor) => before(major, minor + 1, 0),
            None => before(major + 1, 0, 0),
        };
        set.push(Comparator(
            Operator::GreaterOrEqual,
            partial.lowest_of_any(major),
        ));
        set.push(Comparator(Operator::Less, upper));
        return Some(());
    }

    let (operator, rest) = [
        (">=", Operator::GreaterOrEqual),
        ("<=", Operator::LessOrEqual),
        (">", Operator::Greater),
        ("<", Operator::Less),
        ("=", Operator::Equal),
        ("", Operator::Equal),
    ]
    .into_iter()
    .find_map(|(symbol, operator)| Some((operator, word.strip_prefix(symbol)?)))?;
    let partial = Partial::parse(rest)?;
    let is_out_of_order = partial.major.is_none() && partial.minor.is_some()
        || partial.minor.is_none() && partial.patch.is_some();
    if is_out_of_order {
        return None;
    }
    let Some(major) = partial.major else {
        if matches!(operator, Operator::Greater | Operator::Less) {
            set.push(Comparator(Operator::Less, before(0, 0, 0)));
        }
        return Some(());
    };
    if partial.patch.is_some() {
        set.push(Comparator(operator, partial.lowest(major)?));
        return Some(());
    }
    let minor = partial.minor.unwrap_or(0);
    let next = match partial.minor {
        Some(minor) => [major, minor + 1, 0],
        None => [major + 1, 0, 0],
    };
    let release = |[major, minor, patch]: [u64; 3]| version(major, minor, patch);
    let prerelease = |[major, minor, patch]: [u64; 3]| before(major, minor, patch);
    match operator {
        Operator::Equal => {
            set.push(Comparator(
                Operator::GreaterOrEqual,
                release([major, minor, 0]),
            ));
            set.push(Comparator(Operator::Less, prerelease(next)));
        }
        Operator::Greater => set.push(Comparator(Operator::GreaterOrEqual, release(next))),
        Operator::GreaterOrEqual => {
            set.push(Comparator(operator, release([major, minor, 0])));
        }
        Operator::Less => set.push(Comparator(operator, prerelease([major, minor, 0]))),
        Operator::LessOrEqual => set.push(Comparator(Operator::Less, prerelease(next))),
    }
    Some(())
}

impl Partial {
    fn parse(text: &str) -> Option<Self> {
        let digits = text.trim_start_matches(['v', '=']);
        let prefix = &text[..text.len() - digits.len()];
        let (numbers, prerelease) = match digits.split_once('-') {
            Some((numbers, prerelease)) => (numbers, Some(prerelease)),
            None => (digits, None),
        };
        let parts: Vec<Option<u64>> = numbers.split('.').map(parse_part).collect::<Option<_>>()?;
        if parts.len() > 3 || prerelease.is_some() && parts.len() < 3 {
            return None;
        }
        Some(Self {
            has_extra_prefix: !matches!(prefix, "" | "v"),
            major: parts[0],
            minor: parts.get(1).copied().flatten(),
            patch: parts.get(2).copied().flatten(),
            prerelease: match prerelease {
                Some(text) => Prerelease::parse(text)?,
                None => Prerelease::default(),
            },
        })
    }

    /// The version itself, or the first release that its missing parts allow.
    fn lowest_of_any(self, major: u64) -> Version {
        match (self.minor, self.patch) {
            (Some(minor), Some(patch)) => Version {
                numbers: [major, minor, patch],
                prerelease: self.prerelease,
            },
            (minor, _) => version(major, minor.unwrap_or(0), 0),
        }
    }

    /// As `lowest_of_any`, for places that allow a complete version one `v` at most.
    fn lowest(self, major: u64) -> Option<Version> {
        let is_complete = self.minor.is_some() && self.patch.is_some();
        (!is_complete || !self.has_extra_prefix).then(|| self.lowest_of_any(major))
    }
}

impl Prerelease {
    fn parse(text: &str) -> Option<Self> {
        let identifiers = text.split('.').map(|identifier| {
            if identifier.is_empty() || !identifier.chars().all(is_identifier_char) {
                return None;
            }
            if identifier.bytes().any(|byte| !byte.is_ascii_digit()) {
                return Some(Identifier::Text(identifier.to_owned()));
            }
            let has_leading_zero = identifier.len() > 1 && identifier.starts_with('0');
            (!has_leading_zero).then(|| Identifier::Number(identifier.parse().unwrap_or(u128::MAX)))
        });
        identifiers.collect::<Option<_>>().map(Self)
    }
}

/// A number, or `Some(None)` for a wildcard.
fn parse_part(text: &str) -> Option<Option<u64>> {
    if matches!(text, "*" | "X" | "x") {
        return Some(None);
    }
    let is_number = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    if !is_number || text.len() > 1 && text.starts_with('0') {
        return None;
    }
    let number = text.parse().ok().filter(|&number| number <= MAX_NUMBER)?;
    Some(Some(number))
}

fn is_identifier_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-'
}

fn version(major: u64, minor: u64, patch: u64) -> Version {
    Version {
        numbers: [major, minor, patch],
        prerelease: Prerelease::default(),
    }
}

/// The first prerelease of a version, which every other version below it comes before.
fn before(major: u64, minor: u64, patch: u64) -> Version {
    Version {
        numbers: [major, minor, patch],
        prerelease: Prerelease(vec![Identifier::Number(0)]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(range: &str) -> Option<String> {
        let version = min_version(range)?;
        let [major, minor, patch] = version.numbers;
        let prerelease = version
            .prerelease
            .0
            .iter()
            .map(|identifier| match identifier {
                Identifier::Number(number) => number.to_string(),
                Identifier::Text(text) => text.clone(),
            });
        let prerelease: Vec<String> = prerelease.collect();
        let separator = if prerelease.is_empty() { "" } else { "-" };
        Some(format!(
            "{major}.{minor}.{patch}{separator}{}",
            prerelease.join(".")
        ))
    }

    #[test]
    fn finds_the_lowest_allowed_version() {
        for (range, expected) in [
            ("", "0.0.0"),
            ("*", "0.0.0"),
            ("<2", "0.0.0"),
            ("1", "1.0.0"),
            ("v1.2.3+build.5", "1.2.3"),
            ("1.2.x", "1.2.0"),
            ("^1.2.3-beta.2", "1.2.3-beta.2"),
            ("~> 1.2", "1.2.0"),
            ("> 10", "11.0.0"),
            (">1.2", "1.3.0"),
            (">1.2.3", "1.2.4"),
            (">1.2.3-rc.1", "1.2.3-rc.1.0"),
            (">=1.2 <3", "1.2.0"),
            ("1.2 - 2", "1.2.0"),
            ("^3 || ^2", "2.0.0"),
        ] {
            assert_eq!(text(range).as_deref(), Some(expected), "{range}");
        }
    }

    #[test]
    fn rejects_malformed_and_impossible_ranges() {
        for range in [
            "latest",
            "workspace:*",
            "1.2.3.4",
            "01",
            "1.2-beta",
            "x.1",
            ">",
            "<0",
            ">2 <1",
            "9007199254740992",
        ] {
            assert_eq!(text(range), None, "{range}");
        }
    }
}
