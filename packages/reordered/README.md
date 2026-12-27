# @the-stranger/reordered

Node.js bindings for [`reordered`](../../crates/reordered/README.md), which sorts JSON, YAML, Markdown frontmatter and `package.json` text without reformatting it. This package is not published yet.

## Usage

```ts
import { PackageJsonSorter, Sorter } from '@the-stranger/reordered'

const sorter = new Sorter({
  objectKeys: {
    overrides: [{ order: ['name', 'version'], pathPattern: '' }],
  },
})

sorter.jsonc('{ "version": "1.0.0", "name": "example" } // kept')
// { "name": "example", "version": "1.0.0" } // kept

new PackageJsonSorter().sort('{ "version": "1.0.0", "name": "example" }')
// { "name": "example", "version": "1.0.0" }
```

`Sorter` also has `json`, `yaml` and `frontmatter` methods. A `Sorter` validates its rules once, so reuse it across documents.

Set `yamlLineWidth` to 80 to rewrap long YAML strings the way Ordered does. Without it, wrapping stays as written.

Options have the same shape as in [Ordered](../ordered/README.md), with regular expressions allowed in `pathPattern`. The crate's README lists [the differences](../../crates/reordered/README.md#differences-from-the-typescript-package). Malformed documents and invalid options throw an `Error`. To skip Markdown files with invalid frontmatter, use `tryFrontmatter`, which sorts like `frontmatter` but returns `undefined` for them.

## Development

Install the Rust version in `rust-toolchain.toml`, which `mise install` does. Then:

```bash
pnpm nx run reordered-napi:build
pnpm nx run reordered-napi:vitest:test
```

`build-native` compiles the addon for the current platform into `native`, which is not committed. Add `--configuration=local` for a faster build without optimizations.
