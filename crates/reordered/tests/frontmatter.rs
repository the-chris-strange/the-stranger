#![cfg(feature = "frontmatter")]

use reordered::{Error, SortOptions, Sorter};

#[test]
fn keeps_line_endings() {
    let sorter = Sorter::new(SortOptions::default()).unwrap();
    assert_eq!(
        sorter
            .frontmatter("---\r\nb: 1\r\na: 2\r\n---\r\n\r\n# Body\r\n")
            .unwrap(),
        "---\r\na: 2\r\nb: 1\r\n---\r\n\r\n# Body\r\n"
    );
}

#[test]
fn rejects_malformed_frontmatter() {
    let sorter = Sorter::new(SortOptions::default()).unwrap();
    let result = sorter.frontmatter("---\na: 1\na: 2\n---\nbody\n");
    assert!(matches!(result, Err(Error::Parse(_))));
}

#[test]
fn try_frontmatter_returns_none_for_malformed_frontmatter() {
    let sorter = Sorter::new(SortOptions::default()).unwrap();
    assert_eq!(sorter.try_frontmatter("---\na: 1\na: 2\n---\nbody\n"), None);
    assert_eq!(
        sorter
            .try_frontmatter("---\nb: 1\na: 2\n---\nbody\n")
            .as_deref(),
        Some("---\na: 2\nb: 1\n---\nbody\n")
    );
    assert_eq!(sorter.try_frontmatter("body\n").as_deref(), Some("body\n"));
}
