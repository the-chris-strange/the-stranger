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

The root `mise.toml` enables idiomatic version files for Node and pnpm. Exact versions live in root `package.json`:
`devEngines.runtime` selects development Node and `packageManager` selects pnpm. No global mise setting is required.
Published packages support Node 24 and 26; development uses Node 26. CI runs against all supported versions.

Use `pnpm nx` to run workspace tasks. `pnpm constraints` checks package metadata and shared dependency versions;
`pnpm constraints --fix` applies corrections. The Nx command wrapper loads optional `.env`, `.env.ci`, `.env.dev`, and
`.env.production` files in that order; existing shell variables take precedence.

Internal dependencies use `workspace:*`. Nx builds packages into `dist`, and pnpm packs/publishes those artifacts using
each package's `publishConfig.directory`. Pnpm converts workspace protocols to exact versions during packaging. Public
Yarn configuration helpers remain supported independently of workspace tooling.

### Compiler and tooling APIs

Builds use the standard `@nx/js:tsc` executor and typechecks run `tsc --build` over library and test configs. Both use
the workspace TypeScript 6 installation, shared with Nx and typescript-eslint. Run `pnpm build` and `pnpm typecheck`.

Published Nx integrations support Nx 23 and 24. The ESLint packages require ESLint 10; Vite and Vitest integrations
target Vite 8 and Vitest 5.

## Releasing

Preview the versions selected from conventional commits without changing files or publishing:

```shell
pnpm release --dry-run
```

When the preview is correct, run the release. The command versions the packages, gets a fresh npm one-time password from
the `NPM` item in 1Password, and publishes the changed packages publicly:

```shell
pnpm release
```
