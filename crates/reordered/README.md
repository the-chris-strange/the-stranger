# reordered

Sort JSON, YAML and Markdown frontmatter with configurable key and array ordering, moving text without reformatting it. This is the Rust version of [Ordered](../../packages/ordered/README.md), in progress: `package.json` is not implemented and the crate is not published yet.

## Usage

```rust
use reordered::Sorter;
use reordered::options::{KeyOrder, ObjectKeyOptions, ObjectKeyOverride, SortOptions};

let sorter = Sorter::new(SortOptions {
    object_keys: ObjectKeyOptions {
        overrides: vec![ObjectKeyOverride {
            path_pattern: "".into(),
            order: Some(KeyOrder::Named(vec!["name".into(), "version".into()])),
            ..Default::default()
        }],
        ..Default::default()
    },
    ..Default::default()
})?;

let sorted = sorter.jsonc(
    r#"{
  "license": "MIT", // see LICENSE
  // set by the release script
  "version": "1.0.0",
  "name": "example"
}"#,
)?;

assert_eq!(
    sorted,
    r#"{
  "name": "example",
  // set by the release script
  "version": "1.0.0",
  "license": "MIT" // see LICENSE
}"#
);
# Ok::<(), reordered::Error>(())
```

A `Sorter` validates its rules once, so reuse it across documents.

| Method                | Accepts                                                                    |
| --------------------- | -------------------------------------------------------------------------- |
| `Sorter::json`        | Standard JSON only.                                                        |
| `Sorter::jsonc`       | JSON with comments, trailing commas or JSON5 syntax.                       |
| `Sorter::yaml`        | YAML 1.2, with any number of documents.                                    |
| `Sorter::frontmatter` | Markdown, sorting the YAML between `---` lines at the start, if there are. |

In YAML, a comment moves with the entry below it, or with the entry above it when it is indented further than the entries. An anchor stays before its aliases, even if the requested order says otherwise.

## Features

| Feature       | Default | Adds                                                       |
| ------------- | ------- | ---------------------------------------------------------- |
| `frontmatter` | Yes     | `Sorter::frontmatter`. Also turns on `yaml`.               |
| `json`        | Yes     | `Sorter::json` and `Sorter::jsonc`                         |
| `serde`       | No      | Reading and writing options in the TypeScript JSON format. |
| `yaml`        | Yes     | `Sorter::yaml`                                             |

In serialized options, write a regular expression path pattern as `{ "regex": "^jobs", "flags": "i" }`.

## Differences from the TypeScript package

- **Formatting is kept.** `sortJsonString` and `sortYamlString` rewrite indentation, spacing and some quoting; this crate only moves text.
- **Duplicate JSON keys and large numbers are kept.** `sortJsonString` goes through `JSON.parse`, which drops the first and rounds the second.
- **Integer-like keys follow the requested order**, where JavaScript objects always put them first.
- **The locale is explicit.** `locale` and `natural` sorting use the Unicode root order unless `SortOptions::locale` is set. The TypeScript package uses the runtime's locale.
- **Bad patterns fail early.** An invalid path pattern is an error from `Sorter::new`, not when a document is sorted.
- **`*` in a path matches any property name.** In the TypeScript package it skips names containing a line break.
- **Half surrogate pairs are errors.** JavaScript accepts strings such as `"\ud800"`, which Rust strings cannot hold.
- **YAML comments move with their entry.** `sortYamlString` can leave the comment above a nested collection's first entry behind.
- **Invalid frontmatter is an error.** `sortFrontmatter` returns such a document unchanged.
- **A YAML alias sorts as what it refers to.** In the TypeScript package, an alias to an object is not compared as an object.
- **YAML keys such as `1.5` are property names in paths.** The TypeScript package treats every number as an index. Both treat whole numbers from 0 that way.
- **YAML follows version 1.2 more strictly**, so some malformed documents that `sortYamlString` accepts are errors, and a carriage return must come before a line feed.
- `allowLineSeparatedGroups`, which has no effect in the TypeScript package, is not accepted.

## Development

```bash
cargo test --all-features
cargo clippy --all-features --all-targets -- -D warnings
cargo fmt --check
```

Both versions run the cases in [`packages/ordered/fixtures`](../../packages/ordered/fixtures). Add a case there when a behavior applies to both.
