import { afterAll, beforeEach, describe, expect, it, vi } from 'vitest'

import type { Tree } from '@nx/devkit'

import type { addDependencies } from './dependencies'
import type { ViteConfigSchema } from './schema'

import { createTestTree } from '../../test/utils/create-test-tree'
import { viteConfigGenerator } from './generator'

vi.mock(import('./tsconfig.ts'))
vi.mock(import('./dependencies.ts'), async importOriginal => ({
  ...(await importOriginal()),
  addDependencies: vi.fn<typeof addDependencies>(),
}))

describe('vite config generator', () => {
  let tree: Tree
  let options: ViteConfigSchema

  beforeEach(() => {
    options = {
      force: true,
      project: 'test',
      skipFormat: true,
    }
    tree = createTestTree('test')
  })

  afterAll(() => {
    vi.resetAllMocks()
    vi.resetModules()
  })

  it('creates a config by default', async () => {
    await viteConfigGenerator(tree, options)
    expect(tree.exists('packages/test/vite.config.mts')).toBe(true)
  })

  it('sets import path for react plugin if swc is not set', async () => {
    options.react = true
    options.swc = false
    await viteConfigGenerator(tree, options)
    expect(tree.read('packages/test/vite.config.mts', 'utf8')).toContain(
      "import react from '@vitejs/plugin-react'\nimport { defineConfig } from 'vite'\n",
    )
  })

  it('sets import path for react plugin if swc is set', async () => {
    options.react = true
    options.swc = true
    await viteConfigGenerator(tree, options)
    expect(tree.read('packages/test/vite.config.mts', 'utf8')).toContain(
      "import react from '@vitejs/plugin-react-swc'",
    )
  })

  it("doesn't generate tsconfigs if skipTsconfigs is true", async () => {
    options.skipTsconfigs = true
    const spy = vi.spyOn(await import('./tsconfig.js'), 'generateTsc')
    spy.mockReset()
    await viteConfigGenerator(tree, options)
    expect(spy).not.toHaveBeenCalled()
  })

  it('renders `formats` correctly', async () => {
    options.formats = ['es', 'cjs']
    await viteConfigGenerator(tree, options)
    expect(tree.read('packages/test/vite.config.mts', 'utf8')).toContain(
      "formats: ['es' as const, 'cjs' as const]",
    )
  })

  it("doesn't set `target` if no value is provided", async () => {
    options.target = undefined
    await viteConfigGenerator(tree, options)
    expect(tree.read('packages/test/vite.config.mts', 'utf8')).not.toContain(
      'target: [',
    )
  })

  it('renders `target` correctly if a value is provided', async () => {
    options.target = ['node22', 'modules']
    await viteConfigGenerator(tree, options)
    expect(tree.read('packages/test/vite.config.mts', 'utf8')).toContain(
      "target: ['node22', 'modules']",
    )
  })

  it("doesn't set `rollupExternals` if no value is provided", async () => {
    options.rollupExternals = undefined
    await viteConfigGenerator(tree, options)
    expect(tree.read('packages/test/vite.config.mts', 'utf8')).not.toMatch(
      /rollupOptions:\s*\{\s*external:\s*\[.*\]\s*\}/,
    )
  })

  it('renders `rollupExternals` correctly if a value is provided', async () => {
    options.rollupExternals = ['react', 'react-dom']
    await viteConfigGenerator(tree, options)
    expect(tree.read('packages/test/vite.config.mts', 'utf8')).toMatch(
      /rollupOptions:\s*\{\s*external:\s*\[\s*'react', 'react-dom'\s*\]\s*\}/,
    )
  })
})
