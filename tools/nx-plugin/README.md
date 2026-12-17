# @the-stranger/nx-plugin-internal

Private Nx generators and executors used to maintain this workspace. This package is not a consumer-facing API; reusable Nx functionality belongs in [`packages/nx-plugin`](../../packages/nx-plugin).

## Generator

### ESLint config

Generate the repository's default root ESLint configuration:

```shell
pnpm nx generate @the-stranger/nx-plugin-internal:eslint-config --project=
```

Pass a project name to generate `eslint.config.mjs` in that project's root. By default, it extends the workspace root config; `--extend` selects another base config.

```shell
pnpm nx generate @the-stranger/nx-plugin-internal:eslint-config --project=eslint-utils
```

For root generation, `configureOptions` overrides the default `configure()` options and `additionalConfigs` appends JavaScript expressions to that call. Use `force` to overwrite an existing config and `dryRun` to preview changes.

## Executors

Executors are configured as targets in `project.json` or as shared defaults in `nx.json` and run with `pnpm nx run <project>:<target>`.

### Release

`release` prepares versions through Nx Release. Use `publish` with explicit project names to build, pack,
and publish committed versions. Local publishing uses the 1Password SDK for npm OTPs. GitHub Actions
uses OIDC with `oidc`. A dry run previews the selected operation.

```sh
pnpm release --projects=ordered --publish --dryRun
```

### Workspace dependencies

`workspace-dependencies` replaces workspace dependency ranges in a destination `package.json` with concrete workspace versions. `resolvedVersionPrefix` can be `^` (the default), `~`, or an empty string. Without `source`, it reads the current project's manifest; without `destination`, it searches the project's build output.

Set `stage` with an explicit `destination` to copy the package manifest, README, Markdown documentation,
workspace license, and runtime `dist` files before resolving dependencies.

### Write file header

`write-file-header` prepends a string or array of lines to each existing file in `files`, followed by a blank line. Missing files are skipped.

```json
{
  "write-directive-header": {
    "executor": "@the-stranger/nx-plugin-internal:write-file-header",
    "options": {
      "files": ["packages/example/dist/index.d.ts"],
      "header": ["// Generated declaration metadata", "/// <reference path=\"./types.d.ts\" preserve=\"true\" />"]
    }
  }
}
```

## Development

Build and test this project through Nx:

```shell
pnpm nx build nx-plugin-internal
pnpm nx run nx-plugin-internal:vitest:test
```
