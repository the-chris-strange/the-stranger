//! Runs the cases shared with the TypeScript package.
#![cfg(all(feature = "frontmatter", feature = "package-json", feature = "serde"))]

use std::path::Path;

use reordered::options::PathPattern;
use reordered::{Error, PackageJsonSorter, PathMatcher, PathSegment, SortOptions, Sorter};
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

/// Block YAML for a JSON value, whose strings and empty collections YAML reads the same way.
fn block_yaml(value: &Value, indent: usize) -> String {
    let pad = " ".repeat(indent);
    let entry = |key: String, value: &Value| {
        let nested = match value {
            Value::Array(items) => !items.is_empty(),
            Value::Object(fields) => !fields.is_empty(),
            _ => false,
        };
        let separator = if nested { "\n" } else { " " };
        let value = block_yaml(value, indent + 2);
        let end = if nested { "" } else { "\n" };
        format!("{pad}{key}{separator}{value}{end}")
    };
    match value {
        Value::Array(items) if !items.is_empty() => {
            items.iter().map(|item| entry("-".into(), item)).collect()
        }
        Value::Object(fields) if !fields.is_empty() => fields
            .iter()
            .map(|(key, value)| entry(format!("{}:", Value::from(key.as_str())), value))
            .collect(),
        scalar => scalar.to_string(),
    }
}

#[test]
fn sorts_values_as_yaml() {
    for case in load("values.json") {
        let options: SortOptions = serde_json::from_value(case["options"].clone()).unwrap();
        let sorter = Sorter::new(options).unwrap();
        let (input, expected) = (&case["input"], &case["expected"]);
        let flow = sorter.yaml(&input.to_string()).unwrap();
        assert_eq!(flow, expected.to_string(), "{}", case["name"]);
        let block = sorter.yaml(&block_yaml(input, 0)).unwrap();
        assert_eq!(block, block_yaml(expected, 0), "{}", case["name"]);
    }
}

#[test]
fn sorts_text() {
    type Sort = fn(&Sorter, &str) -> Result<String, Error>;
    let formats: [(&str, Sort); 2] = [
        ("yaml.json", Sorter::yaml),
        ("frontmatter.json", Sorter::frontmatter),
    ];
    for (file, sort) in formats {
        for case in load(file) {
            let options: SortOptions = serde_json::from_value(case["options"].clone()).unwrap();
            let sorter = Sorter::new(options).unwrap();
            let expected = case["expected"].as_str().unwrap();
            let output = sort(&sorter, case["input"].as_str().unwrap()).unwrap();
            assert_eq!(output, expected, "{}", case["name"]);
            assert_eq!(
                sort(&sorter, expected).unwrap(),
                expected,
                "{} again",
                case["name"]
            );
        }
    }
}

#[test]
fn wraps_yaml_strings_as_the_typescript_package_does() {
    let sorter = Sorter::new(SortOptions {
        yaml_line_width: Some(80),
        ..Default::default()
    })
    .unwrap();
    for case in load("yaml-wrapped.json") {
        let expected = case["expected"].as_str().unwrap();
        let output = sorter.yaml(case["input"].as_str().unwrap()).unwrap();
        assert_eq!(output, expected, "{}", case["name"]);
        let again = sorter.yaml(expected).unwrap();
        assert_eq!(again, expected, "{} again", case["name"]);
    }
}

#[test]
fn sorts_package_json() {
    for case in load("package-json.json") {
        let first = match case.get("sortOrder") {
            Some(order) => serde_json::from_value(order.clone()).unwrap(),
            None => Vec::new(),
        };
        let sorter = PackageJsonSorter::new(first);
        let expected = case["expected"].to_string();
        let output = sorter.sort(&case["input"].to_string(), None).unwrap();
        assert_eq!(output, expected, "{}", case["name"]);
        assert_eq!(
            sorter.sort(&expected, None).unwrap(),
            expected,
            "{} again",
            case["name"]
        );
    }
}

#[test]
fn rejects_invalid_yaml() {
    let sorter = Sorter::new(SortOptions::default()).unwrap();
    for case in load("invalid-yaml.json") {
        let result = sorter.yaml(case.as_str().unwrap());
        assert!(matches!(result, Err(Error::Parse(_))), "{case}: {result:?}");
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
