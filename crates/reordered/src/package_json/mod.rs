//! package.json files, whose fields have their own conventional orders.

mod fields;
mod pnpm;
mod range;

use std::cell::OnceCell;
use std::cmp::Ordering;
use std::path::Path;

use crate::Error;
use crate::compare::{Collators, Comparison};
use crate::json::{check_json, parse, value_of};
use crate::options::{SortOrder, SortType};
use crate::value::Value;

pub use fields::PACKAGE_JSON_ORDER;

/// Files that Yarn and pnpm leave in a project. A trailing slash means a directory.
const OTHER_MANAGER_FILES: [&str; 5] = [
    "yarn.lock",
    ".yarn/",
    ".yarnrc.yml",
    "pnpm-lock.yaml",
    "pnpm-workspace.yaml",
];

/// Commands that run every script matching a pattern, one after another in written order.
const RUNS_IN_ORDER: &str =
    r"(?<=^|[\s&;<>|(])(?:run-s|npm-run-all2? .*(?:--sequential|--serial|-s))(?=$|[\s&;<>|)])";

/// Sorts package.json files by the conventions of each field.
///
/// Known fields come first in [`PACKAGE_JSON_ORDER`], then unknown fields, then fields starting
/// with `_`. The contents of unknown fields stay as written.
#[derive(Debug)]
pub struct PackageJsonSorter {
    collators: Collators,
    first: Vec<String>,
}

impl PackageJsonSorter {
    /// Create a sorter that puts the `first` fields before [`PACKAGE_JSON_ORDER`].
    ///
    /// Pass an empty list for the default order.
    #[must_use]
    pub fn new(first: Vec<String>) -> Self {
        Self {
            collators: Collators::new(None).expect("the root locale is always available"),
            first,
        }
    }

    /// Sort a package.json file, moving its text without reformatting it.
    ///
    /// Repeated strings are removed from lists where they have no effect, such as `keywords`.
    ///
    /// npm orders dependencies differently from Yarn and pnpm. When the file does not say which
    /// one it uses, `directory` is checked for the others' files. Without a directory, npm is
    /// assumed.
    ///
    /// # Errors
    ///
    /// Fails when the text is not standard JSON, or when `pnpm.overrides` has several version
    /// ranges for one package and one of them is invalid.
    pub fn sort(&self, text: &str, directory: Option<&Path>) -> Result<String, Error> {
        check_json(text)?;
        let (root, manifest) = parse(text)?;
        let context = Context {
            collators: &self.collators,
            directory,
            manifest: value_of(&manifest),
            uses_npm: OnceCell::new(),
        };
        for (name, value) in fields::properties(&manifest) {
            if name == "pnpm" {
                pnpm::sort(&value, &context)?;
            }
        }
        fields::sort_contents(&manifest, &context);

        let mut order: Vec<&str> = self.first.iter().map(String::as_str).collect();
        order.extend(PACKAGE_JSON_ORDER);
        let is_named = {
            let names: std::collections::HashSet<&str> = order.iter().copied().collect();
            move |key: &str| names.contains(key)
        };
        let ranked = fields::ranked(&order);
        fields::sort_by(&manifest, |a, b| {
            let is_private = |key: &str| !is_named(key) && key.starts_with('_');
            is_private(a).cmp(&is_private(b)).then_with(|| ranked(a, b))
        });
        Ok(root.to_string())
    }
}

/// What sorting one field needs to know about the whole file, as it was before sorting.
struct Context<'a> {
    collators: &'a Collators,
    directory: Option<&'a Path>,
    manifest: Value,
    uses_npm: OnceCell<bool>,
}

impl Context<'_> {
    fn compare_locale(&self, a: &str, b: &str) -> Ordering {
        let how = Comparison {
            case_sensitive: true,
            order: SortOrder::Asc,
            sort_type: SortType::Locale,
        };
        self.collators.compare_strings(how, a, b)
    }

    fn uses_npm(&self) -> bool {
        *self.uses_npm.get_or_init(|| self.detect_npm())
    }

    fn detect_npm(&self) -> bool {
        let field = |name| self.manifest.get(name);
        if let Some(Value::String(manager)) = field("packageManager") {
            return manager.starts_with("npm@");
        }
        let manager = field("devEngines").and_then(|engines| engines.get("packageManager"));
        if let Some(name) = manager.and_then(|manager| manager.get("name"))
            && name.is_truthy()
        {
            return *name == Value::String("npm".to_owned());
        }
        if field("pnpm").is_some_and(Value::is_truthy) {
            return false;
        }
        let npm_engine = field("engines").and_then(|engines| engines.get("npm"));
        if npm_engine.is_some_and(Value::is_truthy) {
            return true;
        }
        self.directory.is_none_or(|directory| {
            OTHER_MANAGER_FILES
                .iter()
                .all(|file| !directory.join(file).exists())
        })
    }

    /// Whether a script depends on the order scripts are written in.
    fn runs_scripts_in_order(&self) -> bool {
        let installed = self.manifest.get("devDependencies");
        let has_runner = ["npm-run-all", "npm-run-all2"]
            .iter()
            .any(|name| installed.is_some_and(|installed| installed.get(name).is_some()));
        if !has_runner {
            return false;
        }
        let runs_in_order = regress::Regex::new(RUNS_IN_ORDER).expect("the pattern is valid");
        ["scripts", "betterScripts"].iter().any(|field| {
            let Some(Value::Object(scripts)) = self.manifest.get(field) else {
                return false;
            };
            scripts.iter().any(|(_, command)| match command {
                Value::String(command) => {
                    command.contains('*') && runs_in_order.find(command).is_some()
                }
                _ => false,
            })
        })
    }
}
