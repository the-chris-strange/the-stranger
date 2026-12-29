import { type Tree, addDependenciesToPackageJson, logger, readJson } from '@nx/devkit'

import type { PackageJson } from 'type-fest'

import { getDefaultVersion } from './default-versions'

/**
 * Add dependencies to a project's package.json, using the versions specified in the workspace's root package.json. Dependencies that the workspace doesn't declare use this plugin's default versions.
 * @param tree the NX virtual file system
 * @param dependencies an array of package names to add to the project's dependencies
 * @param devDependencies an array of package names to add to the project's devDependencies
 * @param packageJsonPath the path to the project's package.json
 * @throws {Error} if any dependency is not listed in the root package.json and has no default version
 */
export function addDependenciesToProject(
  tree: Tree,
  dependencies: string[] = [],
  devDependencies: string[] = [],
  packageJsonPath?: string,
) {
  const rootPkgJson = readJson<PackageJson>(tree, 'package.json')
  const names = [...dependencies, ...devDependencies]
  const versions = new Map<string, string>()

  for (const name of names) {
    const version = findWorkspaceVersion(name, rootPkgJson) ?? getDefaultVersion(name)
    if (version !== undefined) {
      versions.set(name, version)
    }
  }

  const missing = names.filter(name => !versions.has(name))
  if (missing.length > 0) {
    throw new Error(`The workspace does not depend on ${missing.join(', ')}`)
  }

  const defaults = names.filter(
    name => findWorkspaceVersion(name, rootPkgJson) === undefined,
  )
  if (defaults.length > 0) {
    const packages = defaults.map(name => `${name}@${versions.get(name)}`)
    logger.info(
      `Using default versions for packages missing from the root package.json: ${packages.join(', ')}`,
    )
  }

  const pickVersions = (selected: string[]) =>
    Object.fromEntries([...versions].filter(([name]) => selected.includes(name)))

  addDependenciesToPackageJson(
    tree,
    pickVersions(dependencies),
    pickVersions(devDependencies),
    packageJsonPath,
    true,
  )
}

/**
 * Get the version of a dependency from the workspace's root package.json.
 * @param tree the NX virtual file system
 * @param dependency the name of the dependency
 * @param packageJson a JSON object representing the root package.json file
 * @returns the version of the dependency
 * @throws {Error} if the dependency is not listed in the root package.json
 */
export function getWorkspaceVersion(
  tree: Tree,
  dependency: string,
  packageJson?: PackageJson,
) {
  packageJson ??= readJson<PackageJson>(tree, 'package.json')
  const version = findWorkspaceVersion(dependency, packageJson)

  if (version === undefined) {
    throw new Error(`The workspace does not depend on ${dependency}`)
  }

  return version
}

function findWorkspaceVersion(dependency: string, packageJson: PackageJson) {
  return (
    packageJson.dependencies?.[dependency] ?? packageJson.devDependencies?.[dependency]
  )
}
