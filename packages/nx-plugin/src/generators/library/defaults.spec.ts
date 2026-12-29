import { type Tree, logger, NX_VERSION, readJson } from '@nx/devkit'
import { beforeEach, describe, expect, it, vi } from 'vitest'

import type { PackageJson } from 'type-fest'

import { createTestTree } from '../../test/utils/create-test-tree'
import libraryGenerator from './generator'

describe('library generator in a workspace without tool dependencies', () => {
  let tree: Tree

  beforeEach(() => {
    vi.spyOn(logger, 'info').mockReturnValue()
    tree = createTestTree()
    // Nx installs the formatter it detects, which needs a real workspace.
    tree.delete('.oxfmtrc.json')
  })

  it('adds the ESLint dependencies with the default options', async () => {
    await libraryGenerator(tree, { name: 'sample', skipFormat: true })

    expect(
      readJson<PackageJson>(tree, 'packages/sample/package.json').devDependencies,
    ).toMatchObject({
      '@nx/eslint-plugin': NX_VERSION,
      '@the-stranger/eslint-config': expect.any(String),
      'eslint': '^10.0.0',
      'typescript': expect.any(String),
    })
  })

  it.each([
    ['jest', ['@jest/globals', '@nx/jest', 'jest', 'nx', 'ts-jest']],
    ['vitest', ['@nx/vitest', 'nx', 'vitest']],
  ] as const)('adds the %s dependencies', async (unitTestRunner, expected) => {
    await libraryGenerator(tree, { name: 'sample', skipFormat: true, unitTestRunner })

    const { devDependencies } = readJson<PackageJson>(
      tree,
      'packages/sample/package.json',
    )
    expect(Object.keys(devDependencies ?? {})).toStrictEqual(
      expect.arrayContaining([...expected]),
    )
  })

  it.each([
    [false, '@vitejs/plugin-react'],
    [true, '@vitejs/plugin-react-swc'],
  ])('configures the Vite React plugin when `swc` is %s', async (swc, plugin) => {
    await libraryGenerator(tree, {
      bundler: 'vite',
      name: 'sample',
      react: true,
      skipFormat: true,
      swc,
    })

    const { devDependencies, name } = readJson<PackageJson>(
      tree,
      'packages/sample/package.json',
    )
    expect(name).toBe('@proj/sample')
    expect(
      Object.keys(devDependencies ?? {}).filter(e => e.startsWith('@vitejs/')),
    ).toStrictEqual([plugin])
    expect(tree.read('packages/sample/vite.config.mts', 'utf8')).toContain(
      `import react from '${plugin}'`,
    )
  })

  it('creates a manifest for a library without a bundler', async () => {
    await libraryGenerator(tree, { bundler: 'none', name: 'sample', skipFormat: true })

    expect(readJson<PackageJson>(tree, 'packages/sample/package.json')).toMatchObject({
      name: '@proj/sample',
      private: true,
      type: 'module',
    })
  })
})
