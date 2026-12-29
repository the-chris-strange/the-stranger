//! The `pnpm` field.

use std::collections::HashMap;

use jsonc_parser::cst::CstNode;

use super::Context;
use super::fields::{compare_text, properties, ranked, sort_by, sort_deep};
use super::range::{Version, min_version};
use crate::Error;

const FIELDS: [&str; 13] = [
    "peerDependencyRules",
    "neverBuiltDependencies",
    "onlyBuiltDependencies",
    "onlyBuiltDependenciesFile",
    "allowedDeprecatedVersions",
    "allowNonAppliedPatches",
    "updateConfig",
    "auditConfig",
    "requiredScripts",
    "supportedArchitectures",
    "overrides",
    "patchedDependencies",
    "packageExtensions",
];

pub(super) fn sort(node: &CstNode, context: &Context) -> Result<(), Error> {
    sort_deep(node, &ranked(&FIELDS));
    for (name, value) in properties(node) {
        if name == "overrides" {
            sort_overrides(&value, context)?;
        }
    }
    Ok(())
}

/// Sort overrides by package, then by the lowest version each one applies to.
fn sort_overrides(node: &CstNode, context: &Context) -> Result<(), Error> {
    let properties = properties(node);
    let selectors: Vec<(&str, &str, Option<&str>)> = properties
        .iter()
        .map(|(key, _)| {
            let (name, range) = split_selector(key);
            (key.as_str(), name, range)
        })
        .collect();
    let mut ranges_per_name: HashMap<&str, usize> = HashMap::new();
    for (_, name, _) in selectors.iter().filter(|(.., range)| range.is_some()) {
        *ranges_per_name.entry(name).or_default() += 1;
    }

    let mut targets: HashMap<&str, (&str, bool, Option<Version>)> = HashMap::new();
    for (key, name, range) in selectors {
        let version = match range {
            // A range that is never compared can be anything, such as a tag.
            Some(range) if ranges_per_name[name] > 1 => {
                let version = min_version(range).ok_or_else(|| {
                    Error::Parse(format!("no version satisfies the pnpm override `{key}`"))
                })?;
                Some(version)
            }
            _ => None,
        };
        targets.insert(key, (name, range.is_some(), version));
    }
    sort_by(node, |a, b| {
        let (a_name, a_has_range, a_version) = &targets[a];
        let (b_name, b_has_range, b_version) = &targets[b];
        context
            .compare_locale(a_name, b_name)
            .then_with(|| compare_text(a_name, b_name))
            // Without a range, an override comes before the others for its package.
            .then_with(|| a_has_range.cmp(b_has_range))
            .then_with(|| a_version.cmp(b_version))
    });
    Ok(())
}

/// Split `parent@range>child` into the parent and its range.
fn split_selector(selector: &str) -> (&str, Option<&str>) {
    let mut parent = selector;
    for (index, _) in selector.match_indices('>') {
        let (before, after) = (&selector[..index], &selector[index + 1..]);
        if !starts_comparison(before, after) {
            parent = before.trim_end();
            break;
        }
    }
    match parent.rfind('@') {
        None | Some(0) => (selector, None),
        Some(at) => {
            let range = &parent[at + 1..];
            (&parent[..at], (!range.is_empty()).then_some(range))
        }
    }
}

/// Whether the `>` between two pieces of text is part of a range, not a parent separator.
fn starts_comparison(before: &str, after: &str) -> bool {
    if before.trim_end().ends_with('@') {
        return true;
    }
    let version = after.strip_prefix('=').unwrap_or(after).trim_start();
    let is_version = version.starts_with(['x', 'X', '*'])
        || version
            .strip_prefix('v')
            .unwrap_or(version)
            .starts_with(|c: char| c.is_ascii_digit());
    is_version && before.ends_with(|c: char| c.is_whitespace() || c == '|')
}
