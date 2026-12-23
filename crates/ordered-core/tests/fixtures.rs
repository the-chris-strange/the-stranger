//! Runs the cases shared with the TypeScript package.
#![cfg(all(feature = "json", feature = "serde"))]

use std::path::Path;

use ordered_core::options::PathPattern;
use ordered_core::{Error, PathMatcher, PathSegment, SortOptions, Sorter};
use serde_json::Value;

fn load(name: &str) -> Vec<Value> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/ordered/fixtures")
        .join(name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
    let cases: Vec<Value> = serde_json::from_str(&text).unwrap();
    assert!(!cases.is_empty(), "{name} has no cases");
    cases
}

#[test]
fn sorts_values() {
    for case in load("values.json") {
        let options: SortOptions = serde_json::from_value(case["options"].clone()).unwrap();
        let sorter = Sorter::new(options).unwrap();
        let input = case["input"].to_string();
        let expected = case["expected"].to_string();
        assert_eq!(sorter.json(&input).unwrap(), expected, "{}", case["name"]);
        assert_eq!(sorter.jsonc(&input).unwrap(), expected, "{}", case["name"]);
        assert_eq!(
            sorter.json(&expected).unwrap(),
            expected,
            "{} again",
            case["name"]
        );
    }
}

#[test]
fn matches_paths() {
    for case in load("paths.json") {
        let pattern: PathPattern = serde_json::from_value(case["pattern"].clone()).unwrap();
        let path: Vec<PathSegment> = case["path"]
            .as_array()
            .unwrap()
            .iter()
            .map(|segment| match segment {
                Value::Number(index) => {
                    PathSegment::Index(index.as_u64().unwrap().try_into().unwrap())
                }
                key => PathSegment::Key(key.as_str().unwrap().to_owned()),
            })
            .collect();
        let matched = PathMatcher::new(&pattern).unwrap().matches(&path);
        assert_eq!(matched, case["matches"].as_bool().unwrap(), "{case}");
    }
}

#[test]
fn rejects_invalid_json() {
    let sorter = Sorter::new(SortOptions::default()).unwrap();
    for case in load("invalid-json.json") {
        let result = sorter.json(case.as_str().unwrap());
        assert!(matches!(result, Err(Error::Parse(_))), "{case}: {result:?}");
    }
}

#[test]
fn rejects_invalid_patterns() {
    for case in load("invalid-patterns.json") {
        let pattern = PathPattern::Glob(case.as_str().unwrap().to_owned());
        assert!(PathMatcher::new(&pattern).is_err(), "{case}");
    }
}
