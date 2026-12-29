import { type Tree, logger, NX_VERSION, readJson, writeJson } from '@nx/devkit'
import { beforeEach, describe, expect, it, vi } from 'vitest'

import type { PackageJson } from 'type-fest'

import { createTestTree } from '../test/utils/create-test-tree'
import { addDependenciesToProject, getWorkspaceVersion } from './add-dependencies'

let tree: Tree
let packageJson: PackageJson

beforeEach(() => {
  tree = createTestTree({
    name: 'test',
    root: 'packages/test',
    sourceRoot: 'packages/test/src',
  })
  packageJson = {
    dependencies: {
      'some-package': '^1.2.3',
    },
    devDependencies: {
      'another-package': '~4.5.8',
    },
    name: '@tests/root',
    version: '0.0.0',
  }
  writeJson(tree, 'package.json', packageJson)
})

describe('getWorkspaceVersion', () => {
  it('gets the version for a dependency', () => {
    expect(getWorkspaceVersion(tree, 'some-package', packageJson)).toBe('^1.2.3')
  })

  it('throws if the dependency is not found', () => {
    expect(() => {
      getWorkspaceVersion(tree, 'not-there', packageJson)
    }).toThrow()
  })

  it('parses the root package.json if a packageJson object is not provided', () => {
    const spy = vi.spyOn(tree, 'read')

    getWorkspaceVersion(tree, 'some-package')

    // eslint-disable-next-line unicorn/text-encoding-identifier-case
    expect(spy).toHaveBeenCalledExactlyOnceWith('package.json', 'utf-8')
  })

  it('does not parse the root package.json if a packageJson object is provided', () => {
    const spy = vi.spyOn(tree, 'read')

    getWorkspaceVersion(tree, 'some-package', packageJson)

    expect(spy).not.toHaveBeenCalled()
  })
})

describe('addDependenciesToProject', () => {
  const projectPackage = 'packages/test/package.json'
  beforeEach(() => {
    writeJson<PackageJson>(tree, projectPackage, {
      name: '@tests/test',
      version: '0.0.0',
    })
  })

  it('adds dependencies to a project', () => {
    addDependenciesToProject(
      tree,
      ['another-package'],
      ['some-package'],
      projectPackage,
    )
    const expected = {
      dependencies: {
        'another-package': '~4.5.8',
      },
      devDependencies: {
        'some-package': '^1.2.3',
      },
    }

    expect(readJson<PackageJson>(tree, projectPackage)).toMatchObject(expected)
  })

  it('uses default versions for packages the workspace does not depend on', () => {
    const info = vi.spyOn(logger, 'info').mockReturnValue()

    addDependenciesToProject(
      tree,
      [],
      ['some-package', 'eslint', '@nx/eslint-plugin'],
      projectPackage,
    )

    expect(readJson<PackageJson>(tree, projectPackage).devDependencies).toStrictEqual({
      '@nx/eslint-plugin': NX_VERSION,
      'eslint': '^10.0.0',
      'some-package': '^1.2.3',
    })
    expect(info).toHaveBeenCalledExactlyOnceWith(
      expect.stringContaining(`eslint@^10.0.0, @nx/eslint-plugin@${NX_VERSION}`),
    )
  })

  it('prefers the workspace version to the default version', () => {
    packageJson.devDependencies = { eslint: '10.1.0' }
    writeJson(tree, 'package.json', packageJson)

    addDependenciesToProject(tree, [], ['eslint'], projectPackage)

    expect(readJson<PackageJson>(tree, projectPackage).devDependencies).toStrictEqual({
      eslint: '10.1.0',
    })
  })

  it('names every package that has no version, without changing the project', () => {
    const before = tree.read(projectPackage, 'utf8')

    expect(() => {
      addDependenciesToProject(
        tree,
        ['unknown-a'],
        ['eslint', 'unknown-b'],
        projectPackage,
      )
    }).toThrow('The workspace does not depend on unknown-a, unknown-b')
    expect(tree.read(projectPackage, 'utf8')).toBe(before)
  })
})
