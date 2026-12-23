//! Text-level behavior that the shared fixtures, which compare compact JSON, cannot show.
#![cfg(feature = "json")]

use ordered_core::options::{ArrayValueOptions, ObjectKeyOptions, SortOptions};
use ordered_core::{Error, Sorter};

fn sorter() -> Sorter {
    Sorter::new(SortOptions::default()).unwrap()
}

#[test]
fn comments_move_with_what_they_describe() {
    let input = r#"// file
{
  // about b
  "b": 1, // beside b
  /* about a */
  "a": [
    "y", // why
    // ex
    "x"
  ]
}
"#;
    let expected = r#"// file
{
  /* about a */
  "a": [
    // ex
    "x",
    "y" // why
  ],
  // about b
  "b": 1 // beside b
}
"#;
    assert_eq!(sorter().jsonc(input).unwrap(), expected);
    assert_eq!(sorter().jsonc(expected).unwrap(), expected);
}

#[test]
fn keeps_text_as_written() {
    let sorted = sorter()
        .json("{\"b\" : 9007199254740993,\r\n\t\"a\":1.0,  \"a\":\"\\u0041\"}\r\n")
        .unwrap();
    for text in ["9007199254740993", "1.0", "\"\\u0041\"", "\r\n\t"] {
        assert!(sorted.contains(text), "{text}: {sorted}");
    }
    assert!(
        sorted.find("1.0") < sorted.find("\\u0041"),
        "duplicates keep their order"
    );
    assert!(sorted.find("\\u0041") < sorted.find("\"b\""));
}

#[test]
fn accepts_json5() {
    let input = "{b: [+2, .5, 0x1, -Infinity, 'x\\\ny'], 'a': 1,}";
    assert_eq!(
        sorter().jsonc(input).unwrap(),
        "{'a': 1, b: [-Infinity, .5, 0x1, +2, 'x\\\ny'],}"
    );
    assert!(sorter().json(input).is_err());
}

#[test]
fn compares_escaped_keys_by_their_meaning() {
    let sorted = sorter().json(r#"{"b":1,"\u0061":2}"#).unwrap();
    assert_eq!(sorted, r#"{"\u0061":2,"b":1}"#);
}

#[test]
fn integer_like_keys_follow_the_requested_order() {
    let options = SortOptions {
        object_keys: ObjectKeyOptions {
            order: Some(ordered_core::options::SortOrder::Desc),
            ..Default::default()
        },
        ..Default::default()
    };
    let sorted = Sorter::new(options)
        .unwrap()
        .json(r#"{"1":1,"b":2}"#)
        .unwrap();
    assert_eq!(sorted, r#"{"b":2,"1":1}"#);
}

#[test]
fn accepts_scalar_and_empty_documents() {
    for text in ["1", " \"a\" ", "null", "{}", "[ ]", "{\n}"] {
        assert_eq!(sorter().json(text).unwrap(), text);
    }
    for text in ["", "  \n", "// only a comment"] {
        assert!(
            matches!(sorter().jsonc(text), Err(Error::Parse(_))),
            "{text:?}"
        );
    }
}

#[test]
fn sorts_large_collections_quickly() {
    let entries: Vec<String> = (0..20_000).rev().map(|n| format!("\"k{n}\":{n}")).collect();
    let sorted = sorter()
        .json(&format!("{{{}}}", entries.join(",")))
        .unwrap();
    assert!(sorted.starts_with("{\"k0\":0,\"k1\":1,\"k10\":10,"));
}

#[test]
fn a_sorter_can_be_shared_between_threads() {
    fn check<T: Send + Sync>() {}
    check::<Sorter>();
    // Arrays can be left alone while keys are sorted.
    let options = SortOptions {
        array_values: ArrayValueOptions {
            min_values: Some(usize::MAX),
            ..Default::default()
        },
        ..Default::default()
    };
    let sorted = Sorter::new(options)
        .unwrap()
        .json(r#"{"b":[2,1],"a":0}"#)
        .unwrap();
    assert_eq!(sorted, r#"{"a":0,"b":[2,1]}"#);
}

#[test]
fn rejects_half_surrogate_pairs() {
    // JavaScript accepts these, but Rust strings cannot hold them.
    assert!(sorter().json(r#"["\ud800"]"#).is_err());
}
