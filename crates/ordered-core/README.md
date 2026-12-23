# ordered-core

Sort JSON with configurable key and array ordering, moving text without reformatting it. This is the Rust version of [Ordered](../../packages/ordered/README.md), in progress: YAML, Markdown frontmatter and `package.json` are not implemented yet.

The crate name is a placeholder and it is not published.

## Usage

```rust
use ordered_core::Sorter;
use ordered_core::options::{KeyOrder, ObjectKeyOptions, ObjectKeyOverride, SortOptions};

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
# Ok::<(), ordered_core::Error>(())
```

`Sorter::json` accepts standard JSON only. `Sorter::jsonc` also accepts comments, trailing commas and JSON5 syntax. A `Sorter` validates its rules once, so reuse it across documents.

## Features

| Feature | Default | Adds                                                       |
| ------- | ------- | ---------------------------------------------------------- |
| `json`  | Yes     | `Sorter::json` and `Sorter::jsonc`                         |
| `serde` | No      | Reading and writing options in the TypeScript JSON format. |

In serialized options, write a regular expression path pattern as `{ "regex": "^jobs", "flags": "i" }`.

## Differences from the TypeScript package

- **Formatting is kept.** `sortJsonString` re-indents its output; this crate only moves text.
- **Duplicate keys and large numbers are kept.** `sortJsonString` goes through `JSON.parse`, which drops the first and rounds the second.
- **Integer-like keys follow the requested order**, where JavaScript objects always put them first.
- **The locale is explicit.** `locale` and `natural` sorting use the Unicode root order unless `SortOptions::locale` is set. The TypeScript package uses the runtime's locale.
- **Bad patterns fail early.** An invalid path pattern is an error from `Sorter::new`, not when a document is sorted.
- **`*` in a path matches any property name.** In the TypeScript package it skips names containing a line break.
- **Half surrogate pairs are errors.** JavaScript accepts strings such as `"\ud800"`, which Rust strings cannot hold.
- `allowLineSeparatedGroups`, which has no effect in the TypeScript package, is not accepted.

## Development

```bash
cargo test --all-features
cargo clippy --all-features --all-targets -- -D warnings
cargo fmt --check
```

Both versions run the cases in [`packages/ordered/fixtures`](../../packages/ordered/fixtures). Add a case there when a behavior applies to both.
