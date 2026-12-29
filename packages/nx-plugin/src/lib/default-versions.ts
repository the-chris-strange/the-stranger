import { existsSync } from 'node:fs'
import { join } from 'node:path'

import { NX_VERSION, readJsonFile } from '@nx/devkit'

import type { PackageJson } from 'type-fest'

/**
 * Versions to use for generator dependencies that the workspace doesn't declare. Keep these within the plugin's supported peer ranges.
 */
const DEFAULT_VERSIONS: Partial<Record<string, string>> = {
  '@jest/globals': '^30.0.0',
  '@vitejs/plugin-react': '^6.0.0',
  '@vitejs/plugin-react-swc': '^4.3.0',
  '@vitest/coverage-v8': '^5.0.0',
  'eslint': '^10.0.0',
  'jest': '^30.0.0',
  'ts-jest': '^29.4.0',
  'typescript': '~6.0.3',
  'vite': '^8.0.0',
  'vite-plugin-dts': '^5.0.0',
  'vitest': '^5.0.0',
}

/**
 * Get the version to use for a package that the workspace doesn't declare.
 * @param dependency the name of the dependency
 * @returns the default version, or `undefined` if the plugin doesn't define one
 */
export function getDefaultVersion(dependency: string) {
  if (dependency === 'nx' || dependency.startsWith('@nx/')) {
    return NX_VERSION
  }

  if (dependency === '@the-stranger/eslint-config') {
    return getEslintConfigVersion()
  }

  return DEFAULT_VERSIONS[dependency]
}

/**
 * Get the version range of the shared ESLint configuration that was released with this plugin.
 * @returns the range from this plugin's optional peer dependency
 */
function getEslintConfigVersion() {
  // Packing replaces the `workspace:^` specifier in the package's root manifest with the released range. The build also copies the original manifest to `dist`, so look above that directory first.
  const manifestPath = ['../../../package.json', '../../package.json']
    .map(path => join(__dirname, path))
    .find(path => existsSync(path))

  if (!manifestPath) {
    return
  }

  const manifest = readJsonFile<PackageJson>(manifestPath)

  return manifest.peerDependencies?.['@the-stranger/eslint-config']
}
