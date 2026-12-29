//! Text-level behavior where the TypeScript package reformats, so the shared fixtures cannot
//! cover it.
#![cfg(feature = "yaml")]

use reordered::options::{ArrayValueOptions, SortOptions};
use reordered::{Error, Sorter};

fn sorter() -> Sorter {
    Sorter::new(SortOptions::default()).unwrap()
}

#[track_caller]
fn assert_sorts(input: &str, expected: &str) {
    assert_eq!(sorter().yaml(input).unwrap(), expected);
    assert_eq!(sorter().yaml(expected).unwrap(), expected, "sorted again");
}

#[test]
fn comments_move_with_what_they_describe() {
    assert_sorts(
        "\
# file

# about c
c: 1 # beside c

# about b
# more about b
b:
  # about z
  z: 1
  y: 2
  # after y
    # deeper
a: 3
  # indented under a
# end
",
        "\
# file

a: 3
  # indented under a

# about b
# more about b
b:
  y: 2
  # about z
  z: 1
  # after y
    # deeper
# about c
c: 1 # beside c
# end
",
    );
}

#[test]
fn schema_comments_stay_first() {
    assert_sorts(
        "# yaml-language-server: $schema=x.json\n# about b\nb: 1\na: 2\n",
        "# yaml-language-server: $schema=x.json\na: 2\n# about b\nb: 1\n",
    );
}

#[test]
fn compact_entries_keep_their_layout() {
    assert_sorts(
        "- b: 1\n  a: 2\n- # first\n  d: 1\n  # about c\n  c: 2",
        "- a: 2\n  b: 1\n- # first\n  # about c\n  c: 2\n  d: 1",
    );
}

#[test]
fn block_scalars_do_not_absorb_what_follows_them() {
    // Kept blank lines belong to the value, and the comment must not become content.
    assert_sorts(
        "c: |+\n  x\n\nb:\n  - |\n    y\n\n# about a\na: >-\n  z\n",
        "# about a\na: >-\n  z\nb:\n  - |\n    y\n\nc: |+\n  x\n\n",
    );
    assert_sorts(
        "x:\n  c: 1\n  b: |\n    text\n    # after x\ny: 1\n",
        "x:\n  b: |\n    text\n    # after x\n  c: 1\ny: 1\n",
    );
    assert_sorts(
        "x:\n  b: |\n    text\n  a: 1\n      # after a\nw: 1\n",
        "w: 1\nx:\n  a: 1\n      # after a\n  b: |\n    text\n",
    );
    // The comment stays last, and its indentation would make it part of `b`.
    assert_sorts(
        "x:\n    b: |\n      text\n    a: 1\n   # end\nw: 1\n",
        "w: 1\nx:\n    a: 1\n    b: |\n      text\n   # end\n",
    );
    assert_sorts(
        "x:\n  b: |\n    text\n  c:\n    - 1\n     # deep\n  a: 1\n",
        "x:\n  a: 1\n  b: |\n    text\n  c:\n    - 1\n     # deep\n",
    );
}

#[test]
fn line_endings_and_byte_order_marks_are_kept() {
    assert_sorts(
        "b: 1\r\na:\r\n  - z\r\n  - y",
        "a:\r\n  - y\r\n  - z\r\nb: 1",
    );
    assert_sorts("\u{feff}b: 1\na: 2\n", "\u{feff}a: 2\nb: 1\n");
    assert!(matches!(
        sorter().yaml("b: 1\ra: 2\n"),
        Err(Error::Parse(_))
    ));
}

#[test]
fn flow_collections_keep_their_spacing() {
    assert_sorts("{b: 1, a: [z, 'y' ,x], }\n", "{a: [x, 'y' ,z], b: 1, }\n");
    assert_sorts("x: [\n  b,\n  a\n]\n", "x: [\n  a,\n  b\n]\n");
}

#[test]
fn flow_comments_move_with_their_values() {
    assert_sorts(
        "x: [ # open\n  c, # about c\n  # about a\n  a,\n  b\n  # end\n]\n",
        "x: [ # open\n  # about a\n  a,\n  b,\n  c # about c\n  # end\n]\n",
    );
    assert_sorts("x: [b, a # why\n  ]\n", "x: [\n    a, # why\n    b\n  ]\n");
}

#[test]
fn directives_and_explicit_keys_are_kept() {
    assert_sorts(
        "%YAML 1.2\n---\n? b\n: 1\n? a\n: 2\n...\n",
        "%YAML 1.2\n---\n? a\n: 2\n? b\n: 1\n...\n",
    );
}

#[test]
fn aliases_sort_as_the_object_they_refer_to() {
    let sorter = Sorter::new(SortOptions {
        array_values: ArrayValueOptions {
            key: Some("id".into()),
            ..Default::default()
        },
        ..Default::default()
    })
    .unwrap();
    assert_eq!(
        sorter
            .yaml("a: &x {id: 2}\nb: [{id: 3}, *x, {id: 1}, text]\n")
            .unwrap(),
        "a: &x {id: 2}\nb: [text, {id: 1}, *x, {id: 3}]\n"
    );
}

#[test]
fn nested_aliases_cannot_expand_without_limit() {
    let mut text = "- &a0 [x, x]\n".to_owned();
    for level in 1..40 {
        let previous = level - 1;
        text.push_str(&format!("- &a{level} [*a{previous}, *a{previous}]\n"));
    }
    assert!(matches!(sorter().yaml(&text), Err(Error::Parse(_))));
}

fn wrap(width: usize, text: &str) -> String {
    let options = SortOptions {
        yaml_line_width: Some(width),
        ..Default::default()
    };
    Sorter::new(options).unwrap().yaml(text).unwrap()
}

#[test]
fn strings_are_only_rewrapped_on_request() {
    let text = "a: one two three four five six seven\nb: one\n  two\n";
    assert_eq!(sorter().yaml(text).unwrap(), text);
    assert_eq!(wrap(0, text), text);
    assert_eq!(
        wrap(30, text),
        "a: one two three four five six\n  seven\nb: one two\n"
    );
}

#[test]
fn rewrapping_keeps_line_endings_and_comments() {
    assert_eq!(
        wrap(
            30,
            "b: 1\r\na: # why\r\n  one two three four five six seven\r\n"
        ),
        "a: # why\r\n  one two three four five six\r\n  seven\r\nb: 1\r\n"
    );
    assert_eq!(
        wrap(
            30,
            "a: >-\r\n  one two three four five six seven\r\nb: 1\r\n"
        ),
        "a: >-\r\n  one two three four five six\r\n  seven\r\nb: 1\r\n"
    );
}

#[test]
fn rewrapping_avoids_changing_what_a_string_means() {
    // A blank line after an escaped line break means different things to different parsers.
    let text = "a: \"one two three four five six seven\\\n\n  eight\"\n";
    assert_eq!(wrap(30, text), text);
    // The parser would take the second line for the start of another document.
    assert_eq!(
        wrap(30, "- [one two three four five --- six seven eight]\n"),
        "- [one two three four\n    five --- six seven eight]\n"
    );
    assert_eq!(
        wrap(
            30,
            "- {a long key of thirty letters: ...\n\n    one two three four five six}\n"
        ),
        "- {a long key of thirty letters: ...\n\n    one two three four five\n    six}\n"
    );
}
