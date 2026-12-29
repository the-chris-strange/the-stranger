//! How each package.json field is sorted.
//!
//! The field policies are adapted from sort-package-json (MIT, Copyright (c) 2015 Keith Cirkel).
//! See THIRD_PARTY_NOTICES.md.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use jsonc_parser::cst::CstNode;

use super::Context;
use crate::json::{property_name, sort_array_by, sort_object_by, value_of};
use crate::value::Value;

type Policy = fn(&CstNode, &Context);

/// Known fields in their default order. Those without a policy keep their contents as written.
const FIELDS: &[(&str, Option<Policy>)] = &[
    ("$schema", None),
    ("name", None),
    ("displayName", None),
    ("version", None),
    ("stableVersion", None),
    ("private", None),
    ("description", None),
    (
        "categories",
        Some(|value, _| remove_repeated_strings(value)),
    ),
    ("keywords", Some(|value, _| remove_repeated_strings(value))),
    ("homepage", None),
    (
        "bugs",
        Some(|value, _| sort_ranked(value, &["url", "email"])),
    ),
    (
        "repository",
        Some(|value, _| sort_ranked(value, &["type", "url"])),
    ),
    (
        "funding",
        Some(|value, _| sort_ranked(value, &["type", "url"])),
    ),
    (
        "license",
        Some(|value, _| sort_ranked(value, &["type", "url"])),
    ),
    ("qna", None),
    (
        "author",
        Some(|value, _| sort_ranked(value, &["name", "email", "url"])),
    ),
    (
        "maintainers",
        Some(|value, _| {
            for_each_element(value, |person| {
                sort_ranked(person, &["name", "email", "url"])
            })
        }),
    ),
    (
        "contributors",
        Some(|value, _| {
            for_each_element(value, |person| {
                sort_ranked(person, &["name", "email", "url"])
            })
        }),
    ),
    ("publisher", None),
    ("sideEffects", None),
    ("type", None),
    ("imports", None),
    ("exports", Some(|value, _| sort_exports(value))),
    ("main", None),
    ("svelte", None),
    ("umd:main", None),
    ("jsdelivr", None),
    ("unpkg", None),
    ("module", None),
    ("source", None),
    ("jsnext:main", None),
    ("browser", None),
    ("react-native", None),
    ("types", None),
    ("typesVersions", None),
    ("typings", None),
    ("style", None),
    ("example", None),
    ("examplestyle", None),
    ("assets", None),
    ("bin", Some(|value, _| sort_by_name(value))),
    ("man", None),
    (
        "directories",
        Some(|value, _| sort_ranked(value, &["lib", "bin", "man", "doc", "example", "test"])),
    ),
    ("files", Some(|value, _| remove_repeated_strings(value))),
    ("workspaces", Some(sort_workspaces)),
    (
        "binary",
        Some(|value, _| {
            sort_ranked(
                value,
                &[
                    "module_name",
                    "module_path",
                    "remote_path",
                    "package_name",
                    "host",
                ],
            )
        }),
    ),
    ("scripts", Some(sort_scripts)),
    ("betterScripts", Some(sort_scripts)),
    ("wireit", Some(|value, _| sort_wireit(value))),
    ("l10n", None),
    ("contributes", Some(|value, _| sort_by_name(value))),
    (
        "activationEvents",
        Some(|value, _| remove_repeated_strings(value)),
    ),
    (
        "husky",
        Some(|value, _| in_property(value, "hooks", |hooks| sort_ranked(hooks, GIT_HOOKS))),
    ),
    (
        "simple-git-hooks",
        Some(|value, _| sort_ranked(value, GIT_HOOKS)),
    ),
    ("pre-commit", None),
    ("commitlint", Some(|value, _| sort_by_name(value))),
    ("lint-staged", None),
    ("nano-staged", None),
    ("config", Some(|value, _| sort_by_name(value))),
    ("nodemonConfig", Some(|value, _| sort_by_name(value))),
    ("browserify", Some(|value, _| sort_by_name(value))),
    ("babel", Some(|value, _| sort_by_name(value))),
    ("browserslist", None),
    ("xo", Some(|value, _| sort_by_name(value))),
    ("prettier", Some(|value, _| sort_prettier(value))),
    ("eslintConfig", Some(sort_eslint)),
    ("eslintIgnore", None),
    ("npmpkgjsonlint", Some(|value, _| sort_by_name(value))),
    (
        "npmPackageJsonLintConfig",
        Some(|value, _| sort_by_name(value)),
    ),
    ("npmpackagejsonlint", Some(|value, _| sort_by_name(value))),
    ("release", Some(|value, _| sort_by_name(value))),
    ("remarkConfig", Some(|value, _| sort_by_name(value))),
    ("stylelint", None),
    ("ava", Some(|value, _| sort_by_name(value))),
    ("jest", Some(|value, _| sort_by_name(value))),
    ("jest-junit", Some(|value, _| sort_by_name(value))),
    ("jest-stare", Some(|value, _| sort_by_name(value))),
    ("mocha", Some(|value, _| sort_by_name(value))),
    ("nyc", Some(|value, _| sort_by_name(value))),
    ("c8", Some(|value, _| sort_by_name(value))),
    ("tap", Some(|value, _| sort_by_name(value))),
    ("oclif", Some(|value, _| sort_deep(value, &compare_text))),
    ("resolutions", Some(|value, _| sort_by_name(value))),
    ("overrides", Some(sort_dependencies)),
    ("dependencies", Some(sort_dependencies)),
    ("devDependencies", Some(sort_dependencies)),
    (
        "dependenciesMeta",
        Some(|value, _| {
            sort_deep(value, &|a, b| {
                compare_text(package_name(a), package_name(b))
            })
        }),
    ),
    ("peerDependencies", Some(sort_dependencies)),
    (
        "peerDependenciesMeta",
        Some(|value, _| sort_deep(value, &compare_text)),
    ),
    ("optionalDependencies", Some(sort_dependencies)),
    ("bundledDependencies", Some(|value, _| sort_strings(value))),
    ("bundleDependencies", Some(|value, _| sort_strings(value))),
    ("extensionPack", Some(|value, _| sort_strings(value))),
    (
        "extensionDependencies",
        Some(|value, _| sort_strings(value)),
    ),
    ("flat", None),
    ("packageManager", None),
    ("engines", Some(|value, _| sort_by_name(value))),
    ("engineStrict", Some(|value, _| sort_by_name(value))),
    (
        "devEngines",
        Some(|value, _| {
            in_property(value, "packageManager", |manager| {
                sort_ranked(manager, &["name", "version", "onFail"])
            })
        }),
    ),
    (
        "volta",
        Some(|value, _| sort_ranked(value, &["node", "npm", "yarn"])),
    ),
    ("languageName", None),
    ("os", None),
    ("cpu", None),
    ("preferGlobal", Some(|value, _| sort_by_name(value))),
    ("publishConfig", Some(|value, _| sort_by_name(value))),
    ("icon", None),
    (
        "badges",
        Some(|value, _| {
            for_each_element(value, |badge| {
                sort_ranked(badge, &["description", "url", "href"])
            })
        }),
    ),
    ("galleryBanner", Some(|value, _| sort_by_name(value))),
    ("preview", None),
    ("markdown", None),
    // Sorted by `pnpm::sort`, which can fail.
    ("pnpm", None),
];

const GIT_HOOKS: &[&str] = &[
    "applypatch-msg",
    "pre-applypatch",
    "post-applypatch",
    "pre-commit",
    "pre-merge-commit",
    "prepare-commit-msg",
    "commit-msg",
    "post-commit",
    "pre-rebase",
    "post-checkout",
    "post-merge",
    "pre-push",
    "pre-receive",
    "update",
    "proc-receive",
    "post-receive",
    "post-update",
    "reference-transaction",
    "push-to-checkout",
    "pre-auto-gc",
    "post-rewrite",
    "sendemail-validate",
    "fsmonitor-watchman",
    "p4-changelist",
    "p4-prepare-changelist",
    "p4-post-changelist",
    "p4-pre-submit",
    "post-index-change",
];

/// The default order of package.json fields, before unknown public and then private fields.
pub static PACKAGE_JSON_ORDER: [&str; FIELDS.len()] = {
    let mut names = [""; FIELDS.len()];
    let mut index = 0;
    while index < names.len() {
        names[index] = FIELDS[index].0;
        index += 1;
    }
    names
};

/// Sort inside every known field of a manifest except `pnpm`.
pub(super) fn sort_contents(manifest: &CstNode, context: &Context) {
    let policies: HashMap<&str, Policy> = FIELDS
        .iter()
        .filter_map(|&(name, policy)| Some((name, policy?)))
        .collect();
    for (name, value) in properties(manifest) {
        if let Some(policy) = policies.get(name.as_str()) {
            policy(&value, context);
        }
    }
}

/// JavaScript's default string order, by UTF-16 code unit.
pub(super) fn compare_text(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// An object's properties, or none for any other value.
pub(super) fn properties(node: &CstNode) -> Vec<(String, CstNode)> {
    let Some(object) = node.as_object() else {
        return Vec::new();
    };
    let properties = object.properties().into_iter();
    properties
        .filter_map(|property| Some((property_name(&property), property.value()?)))
        .collect()
}

fn in_property(node: &CstNode, name: &str, sort: impl Fn(&CstNode)) {
    for (_, value) in properties(node).iter().filter(|(key, _)| key == name) {
        sort(value);
    }
}

fn for_each_element(node: &CstNode, sort: impl Fn(&CstNode)) {
    if let Some(array) = node.as_array() {
        array.elements().iter().for_each(sort);
    }
}

fn for_each_property(node: &CstNode, sort: impl Fn(&CstNode)) {
    for (_, value) in properties(node) {
        sort(&value);
    }
}

pub(super) fn sort_by(node: &CstNode, compare: impl Fn(&str, &str) -> Ordering) {
    if let Some(object) = node.as_object() {
        sort_object_by(&object, |keys| {
            let mut order: Vec<usize> = (0..keys.len()).collect();
            order.sort_by(|&a, &b| compare(&keys[a], &keys[b]));
            order
        });
    }
}

fn sort_by_name(node: &CstNode) {
    sort_by(node, compare_text);
}

pub(super) fn sort_deep(node: &CstNode, compare: &dyn Fn(&str, &str) -> Ordering) {
    for_each_property(node, |value| sort_deep(value, compare));
    sort_by(node, compare);
}

/// Put the named keys first and sort the others by name.
fn sort_ranked<T: AsRef<str>>(node: &CstNode, names: &[T]) {
    sort_by(node, ranked(names));
}

pub(super) fn ranked<T: AsRef<str>>(names: &[T]) -> impl Fn(&str, &str) -> Ordering {
    let mut ranks = HashMap::new();
    for (rank, name) in names.iter().enumerate() {
        ranks.entry(name.as_ref()).or_insert(rank);
    }
    move |a, b| match (ranks.get(a), ranks.get(b)) {
        (Some(a), Some(b)) => a.cmp(b),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => compare_text(a, b),
    }
}

/// The strings in an array that holds nothing else.
fn strings(node: &CstNode) -> Option<Vec<String>> {
    let elements = node.as_array()?.elements();
    let strings = elements.iter().map(|element| match value_of(element) {
        Value::String(text) => Some(text),
        _ => None,
    });
    strings.collect()
}

fn remove_repeated_strings(node: &CstNode) {
    let (Some(array), Some(strings)) = (node.as_array(), strings(node)) else {
        return;
    };
    let mut seen = HashSet::new();
    for (element, text) in array.elements().into_iter().zip(&strings) {
        if !seen.insert(text) {
            element.remove();
        }
    }
}

fn sort_strings(node: &CstNode) {
    remove_repeated_strings(node);
    let (Some(array), Some(strings)) = (node.as_array(), strings(node)) else {
        return;
    };
    let mut order: Vec<usize> = (0..strings.len()).collect();
    order.sort_by(|&a, &b| compare_text(&strings[a], &strings[b]));
    sort_array_by(&array, &order);
}

/// Follow the order the project's package manager writes dependencies in.
fn sort_dependencies(node: &CstNode, context: &Context) {
    if node
        .as_object()
        .is_none_or(|object| object.properties().len() < 2)
    {
        return;
    }
    if context.uses_npm() {
        sort_by(node, |a, b| context.compare_locale(a, b));
    } else {
        sort_by_name(node);
    }
}

fn sort_workspaces(node: &CstNode, context: &Context) {
    in_property(node, "packages", sort_strings);
    in_property(node, "catalog", |catalog| {
        sort_dependencies(catalog, context)
    });
    sort_ranked(node, &["packages", "catalog"]);
}

/// Move `default` last, since conditions match in order, and paths before conditions.
fn sort_exports(node: &CstNode) {
    for_each_property(node, sort_exports);
    let rank = |key: &str| match key {
        "default" => 2,
        key if key.starts_with('.') => 0,
        _ => 1,
    };
    sort_by(node, |a, b| rank(a).cmp(&rank(b)));
}

fn sort_prettier(node: &CstNode) {
    in_property(node, "overrides", |overrides| {
        for_each_element(overrides, |item| {
            in_property(item, "options", sort_by_name);
            sort_by_name(item);
        });
    });
    sort_by(node, |a, b| {
        let is_last = (a == "overrides").cmp(&(b == "overrides"));
        is_last.then_with(|| compare_text(a, b))
    });
}

fn sort_eslint(node: &CstNode, context: &Context) {
    for name in ["env", "globals", "parserOptions", "settings"] {
        in_property(node, name, sort_by_name);
    }
    in_property(node, "overrides", |overrides| {
        for_each_element(overrides, |item| sort_eslint(item, context));
    });
    in_property(node, "rules", |rules| {
        // Core rules come first, then plugins, then scoped plugins.
        let depth = |rule: &str| rule.matches('/').count();
        sort_by(rules, |a, b| {
            let by_depth = depth(a).cmp(&depth(b));
            by_depth.then_with(|| context.compare_locale(a, b))
        });
    });
    let names = [
        "files",
        "excludedFiles",
        "env",
        "parser",
        "parserOptions",
        "settings",
        "plugins",
        "extends",
        "rules",
        "overrides",
        "globals",
        "processor",
        "noInlineConfig",
        "reportUnusedDisableDirectives",
    ];
    sort_ranked(node, &names);
}

fn sort_wireit(node: &CstNode) {
    for_each_property(node, |script| {
        in_property(script, "dependencies", |dependencies| {
            for_each_element(dependencies, |dependency| {
                sort_ranked(dependency, &["script", "cascade"]);
            });
        });
        in_property(script, "env", |env| {
            for_each_property(env, |value| sort_ranked(value, &["external", "default"]));
            sort_by_name(env);
        });
        in_property(script, "service", |service| {
            in_property(service, "readyWhen", sort_by_name);
            sort_ranked(service, &["readyWhen"]);
        });
        sort_ranked(script, &["command", "dependencies", "files", "output"]);
    });
    sort_by_name(node);
}

fn sort_scripts(node: &CstNode, context: &Context) {
    let keys: Vec<String> = properties(node).into_iter().map(|(key, _)| key).collect();
    let present: HashSet<&str> = keys.iter().map(String::as_str).collect();
    let mut with_hooks = HashSet::new();
    let mut names: Vec<&str> = keys
        .iter()
        .map(|key| {
            let base = key.strip_prefix("pre").or_else(|| key.strip_prefix("post"));
            let base = base.unwrap_or(key);
            if NPM_SCRIPTS.contains(&base) || present.contains(base) {
                with_hooks.insert(base);
                base
            } else {
                key
            }
        })
        .collect();
    if !context.runs_scripts_in_order() {
        names.sort_by_cached_key(|name| script_segments(name));
    }
    let order: Vec<String> = names
        .into_iter()
        .flat_map(|name| {
            if with_hooks.contains(name) {
                vec![format!("pre{name}"), name.to_owned(), format!("post{name}")]
            } else {
                vec![name.to_owned()]
            }
        })
        .collect();
    sort_ranked(node, &order);
}

/// Scripts npm runs `pre` and `post` scripts for even when they are not defined.
const NPM_SCRIPTS: [&str; 11] = [
    "install",
    "pack",
    "prepare",
    "publish",
    "restart",
    "shrinkwrap",
    "start",
    "stop",
    "test",
    "uninstall",
    "version",
];

/// Split a name at its colons, so that `build` and `build:js` stay together ahead of `build-all`.
///
/// Consecutive colons are not split.
fn script_segments(name: &str) -> Vec<Vec<u16>> {
    let mut segments = Vec::new();
    let mut rest = name;
    while let Some(colon) = rest.find(':').filter(|&colon| colon > 0) {
        segments.push(rest[..colon].encode_utf16().collect());
        rest = &rest[colon + 1..];
    }
    segments.push(rest.encode_utf16().collect());
    segments
}

/// The name in a specifier such as `@scope/name@1.0.0`.
fn package_name(specifier: &str) -> &str {
    let start = usize::from(specifier.starts_with('@'));
    let end = specifier[start..].find('@');
    end.map_or(specifier, |end| &specifier[..start + end])
}
