# TheStranger

A collection of opinionated plugins & reusable configurations that make my life easier.

## Development setup

Install [mise](https://mise.jdx.dev/getting-started.html) and activate it in your shell (`eval "$(mise activate bash)"`
for Bash), then run:

```sh
mise install
mise exec -- pnpm install --frozen-lockfile
pnpm check
```

The root `mise.toml` enables idiomatic version files for Node, pnpm and Rust. Exact versions live in root `package.json`:
`devEngines.runtime` selects development Node and `packageManager` selects pnpm. `rust-toolchain.toml` selects Rust. No global mise setting is required.
Published packages support Node 24 and 26; development uses Node 26. CI runs against all supported versions.

Use `pnpm nx` to run workspace tasks. `pnpm constraints` checks package metadata and shared dependency versions;
`pnpm constraints --fix` applies corrections.

Internal dependencies use `workspace:*`. Nx builds packages into `dist`, and pnpm packs the artifacts from each package root. Pnpm converts workspace protocols to exact versions during packaging.
Public Yarn configuration helpers remain supported independently of workspace tooling.

### Compiler and tooling APIs

Nx infers TypeScript builds and uses `@nx/js:tsc` where packages copy assets. Typechecks cover library and test configs. Both use
the workspace TypeScript 6 installation, shared with Nx and typescript-eslint. Run `pnpm build` and `pnpm typecheck`.

Published Nx integrations support Nx 23 and 24. The ESLint packages require ESLint 10; Vite and Vitest integrations
target Vite 8 and Vitest 5.

### Rust

`@monodon/rust` adds the Cargo workspace to the Nx project graph. Targets follow the names Nx uses in its own repository:

- `format-native`, `lint-native` and `test-native` run `cargo fmt`, Clippy and `cargo test`. `pnpm check` includes them.
- `build-native` compiles a Node.js addon with napi-rs. TypeScript targets that load the addon depend on it.

Use `pnpm nx run-many -t format-native --configuration=fix` to format Rust code.

## Releasing

Use Nx Release to preview and prepare versions, then commit the manifest changes. For example:

```shell
pnpm release --projects=prettier-plugin --specifier=major --dryRun
pnpm release --projects=prettier-plugin --specifier=major
```

From a clean release commit, preview the tarballs and check their registry status:

```shell
pnpm release --publish --dryRun --projects=ordered,chaotic
```

The first Ordered and Chaotic releases use their committed `0.0.1` versions. After CI passes, sign in to GitHub CLI, npm,
and 1Password Desktop, then set `OP_ACCOUNT_NAME` to your 1Password account name. The SDK uses the npm OTP
field in your Private vault. Set `OP_NPM_OTP_REFERENCE` if that field has a different secret reference.

```shell
pnpm release --publish --projects=ordered
pnpm release --publish --projects=chaotic
```

Install each published version from npm and tag its release commit as `<project>@<version>`.
For subsequent hosted releases, configure npm Trusted Publishing for the repository's `publish.yml` and
`prod-npm` environment. Run the workflow manually from `main` with a comma-separated list of Nx project
names. The workflow verifies CI and previews the selected artifacts before publishing. A retry skips
packages with matching published integrity. Prerelease versions publish under the `next` dist-tag.
