# reordered

Sort JSON, YAML, Markdown frontmatter and `package.json` with configurable key and array ordering, moving text without reformatting it. This is the Rust version of [Ordered](../../packages/ordered/README.md), and is not published yet. For Node.js, use [its bindings](../../packages/reordered/README.md).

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

| Method                    | Accepts                                                                        |
| ------------------------- | ------------------------------------------------------------------------------ |
| `Sorter::json`            | Standard JSON only.                                                            |
| `Sorter::jsonc`           | JSON with comments, trailing commas or JSON5 syntax.                           |
| `Sorter::yaml`            | YAML 1.2, with any number of documents.                                        |
| `Sorter::frontmatter`     | Markdown, sorting the YAML between `---` lines at the start, if there are.     |
| `Sorter::try_frontmatter` | The same as `frontmatter`, but returns `None` when the frontmatter is invalid. |

In YAML, a comment moves with the entry below it, or with the entry above it when it is indented further than the entries. An anchor stays before its aliases, even if the requested order says otherwise.

Set `SortOptions::yaml_line_width` to also rewrap plain, quoted and folded (`>`) strings longer than that many characters. At 80, lines break where the TypeScript package breaks them, which includes splitting a double-quoted string without spaces, such as a long URL, with a backslash. Values never change.

### package.json

`PackageJsonSorter` orders a manifest by the conventions of each field instead of by configurable rules. Pass the fields you want before the default order, `PACKAGE_JSON_ORDER`.

```rust
use reordered::PackageJsonSorter;

let sorter = PackageJsonSorter::new(vec!["type".into()]);
let sorted = sorter.sort(r#"{ "version": "1.0.0", "name": "example", "type": "module" }"#, None)?;

assert_eq!(sorted, r#"{ "type": "module", "name": "example", "version": "1.0.0" }"#);
# Ok::<(), reordered::Error>(())
```

npm orders dependencies differently from Yarn and pnpm. When a manifest does not say which it uses, the second argument is the directory to check for Yarn or pnpm files.

## Features

| Feature        | Default | Adds                                                                       |
| -------------- | ------- | -------------------------------------------------------------------------- |
| `frontmatter`  | Yes     | `Sorter::frontmatter` and `Sorter::try_frontmatter`. Also turns on `yaml`. |
| `json`         | Yes     | `Sorter::json` and `Sorter::jsonc`                                         |
| `package-json` | Yes     | `PackageJsonSorter`. Also turns on `json`.                                 |
| `serde`        | No      | Reading and writing options in the TypeScript JSON format.                 |
| `yaml`         | Yes     | `Sorter::yaml`                                                             |

In serialized options, write a regular expression path pattern as `{ "regex": "^jobs", "flags": "i" }`.

## Differences from the TypeScript package

- **Formatting is kept.** `sortJsonString` and `sortYamlString` rewrite indentation, spacing and some quoting; this crate only moves text. It can also rewrap long YAML strings if you ask it to.
- **Duplicate JSON keys and large numbers are kept.** `sortJsonString` goes through `JSON.parse`, which drops the first and rounds the second.
- **Integer-like keys follow the requested order**, where JavaScript objects always put them first.
- **The locale is explicit.** `locale` and `natural` sorting use the Unicode root order unless `SortOptions::locale` is set. The TypeScript package uses the runtime's locale.
- **Bad patterns fail early.** An invalid path pattern is an error from `Sorter::new`, not when a document is sorted.
- **`*` in a path matches any property name.** In the TypeScript package it skips names containing a line break.
- **Half surrogate pairs are errors.** JavaScript accepts strings such as `"\ud800"`, which Rust strings cannot hold.
- **YAML comments move with their entry.** `sortYamlString` can leave the comment above a nested collection's first entry behind.
- **Invalid frontmatter is an error.** `sortFrontmatter` returns such a document unchanged. Use `Sorter::try_frontmatter` to get `None` instead of an error.
- **A YAML alias sorts as what it refers to.** In the TypeScript package, an alias to an object is not compared as an object.
- **YAML keys such as `1.5` are property names in paths.** The TypeScript package treats every number as an index. Both treat whole numbers from 0 that way.
- **YAML follows version 1.2 more strictly**, so some malformed documents that `sortYamlString` accepts are errors, and a carriage return must come before a line feed.
- `allowLineSeparatedGroups`, which has no effect in the TypeScript package, is not accepted.

For `package.json`:

- **The working directory is never read.** `sortPackageJson` looks for Yarn and pnpm files there by default; this crate assumes npm unless you pass a directory.
- **It takes text, not parsed data**, and returns text with its formatting kept.

## Development

```bash
pnpm nx run-many -p reordered -t format-native lint-native test-native
```

Both versions run the cases in [`packages/ordered/fixtures`](../../packages/ordered/fixtures). Add a case there when a behavior applies to both.

## License

MIT. The `package.json` support includes work from other projects, listed in the [third-party notices](THIRD_PARTY_NOTICES.md).
