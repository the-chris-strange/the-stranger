//! package.json behavior beyond what the shared fixtures cover.
#![cfg(feature = "package-json")]

use std::fs;
use std::path::PathBuf;

use reordered::{Error, PACKAGE_JSON_ORDER, PackageJsonSorter};

const DEPENDENCIES: &str = r#"{"dependencies":{"Z":"1","a":"1"}}"#;
const LOCALE_ORDER: &str = r#"{"dependencies":{"a":"1","Z":"1"}}"#;

fn sorter() -> PackageJsonSorter {
    PackageJsonSorter::new(Vec::new())
}

/// An empty directory, removed when dropped.
struct Directory(PathBuf);

impl Directory {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("reordered-{}-{name}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn keeps_formatting_and_removes_repeated_strings() {
    let input = r#"{
    "keywords": [
        "b",
        "a",
        "b"
    ],
    "version": "1.0.0",
    "files": ["dist", "dist"],
    "name": "example"
}
"#;
    let expected = r#"{
    "name": "example",
    "version": "1.0.0",
    "keywords": [
        "b",
        "a"
    ],
    "files": ["dist"]
}
"#;
    assert_eq!(sorter().sort(input, None).unwrap(), expected);
}

#[test]
fn detects_the_package_manager_from_its_files() {
    assert_eq!(sorter().sort(DEPENDENCIES, None).unwrap(), LOCALE_ORDER);
    let empty = Directory::new("empty");
    let output = sorter().sort(DEPENDENCIES, Some(&empty.0)).unwrap();
    assert_eq!(output, LOCALE_ORDER);

    for name in [
        "yarn.lock",
        ".yarnrc.yml",
        "pnpm-lock.yaml",
        "pnpm-workspace.yaml",
    ] {
        let directory = Directory::new(name);
        fs::write(directory.0.join(name), "").unwrap();
        let output = sorter().sort(DEPENDENCIES, Some(&directory.0)).unwrap();
        assert_eq!(output, DEPENDENCIES, "{name}");
    }

    // Yarn's `.yarn` is a directory, so a file with that name says nothing.
    let directory = Directory::new("yarn");
    fs::write(directory.0.join(".yarn"), "").unwrap();
    let output = sorter().sort(DEPENDENCIES, Some(&directory.0)).unwrap();
    assert_eq!(output, LOCALE_ORDER);
    fs::remove_file(directory.0.join(".yarn")).unwrap();
    fs::create_dir(directory.0.join(".yarn")).unwrap();
    let output = sorter().sort(DEPENDENCIES, Some(&directory.0)).unwrap();
    assert_eq!(output, DEPENDENCIES);
}

#[test]
fn rejects_what_it_cannot_order() {
    for input in [
        "{",
        r#"{"name":"x",}"#,
        r#"{"pnpm":{"overrides":{"foo@invalid":"1","foo@^2":"2"}}}"#,
        r#"{"pnpm":{"overrides":{"foo@>2 <1":"1","foo@^2":"2"}}}"#,
    ] {
        let result = sorter().sort(input, None);
        assert!(
            matches!(result, Err(Error::Parse(_))),
            "{input}: {result:?}"
        );
    }
}

#[test]
fn exposes_the_default_order() {
    assert_eq!(PACKAGE_JSON_ORDER.first(), Some(&"$schema"));
    assert_eq!(PACKAGE_JSON_ORDER.last(), Some(&"pnpm"));
}
