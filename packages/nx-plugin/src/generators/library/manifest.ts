import { join } from 'node:path'

import {
  type ProjectConfiguration,
  type Tree,
  readProjectConfiguration,
} from '@nx/devkit'
import { sortPackageJson } from '@the-stranger/ordered/package-json'

import type { PackageJson } from 'type-fest'

import type { LibrarySchema } from './schema'

import { readJson, writeJson } from '../../lib/json'

/**
 * Create the project's manifest (package.json) if it doesn't exist. Nx omits it for libraries that it doesn't build, unless the workspace uses package manager workspaces.
 * @param tree the NX virtual file system
 * @param project the NX project configuration
 * @param name the name of the project
 */
export function ensureManifest(
  tree: Tree,
  project: ProjectConfiguration,
  name: string,
) {
  const manifestPath = join(project.root, 'package.json')

  if (tree.exists(manifestPath)) {
    return
  }

  const { name: rootName = '' } = readJson<PackageJson>('package.json', tree)
  const scope = /^@[^/]+(?=\/)/.exec(rootName)?.[0]

  writeJson(
    manifestPath,
    {
      name: scope && !name.startsWith('@') ? `${scope}/${name}` : name,
      private: true,
      version: '0.0.1',
    },
    tree,
  )
}

/**
 * Update the project's manifest (package.json) with the configured type and exports.
 * @param tree the NX virtual file system
 * @param config the generator config
 * @param project the NX project configuration
 */
export function updateManifest(
  tree: Tree,
  config: LibrarySchema,
  project?: ProjectConfiguration,
) {
  project ??= readProjectConfiguration(tree, config.name)

  const manifestPath = join(project.root, 'package.json')
  const manifest = readJson<PackageJson>(manifestPath, tree)

  if (config.commonjs) {
    manifest.type = 'commonjs'
  } else {
    manifest.type = 'module'
    manifest.exports = {
      '.': {
        import: manifest.main ?? './src/index.js',
        types: manifest.types ?? './src/index.d.ts',
      },
      './package.json': './package.json',
    }
  }

  writeJson(manifestPath, sortPackageJson(manifest), tree)
}
