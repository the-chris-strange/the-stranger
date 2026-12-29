import type { Tree } from '@nx/devkit'

import type { ViteConfigSchema } from './schema'

import { addDependenciesToProject } from '../../lib/add-dependencies'

export function addDependencies(tree: Tree, options: ViteConfigSchema, pkg: string) {
  const deps = ['nx', '@nx/vite', 'vite', 'vite-plugin-dts']
  if (options.react) {
    deps.push(reactPlugin(options.swc))
  }

  addDependenciesToProject(tree, [], deps, pkg)
}

/**
 * Get the name of the Vite plugin to use for React projects.
 * @param swc whether to use the SWC compiler
 * @returns the package name
 */
export function reactPlugin(swc = false) {
  return swc ? '@vitejs/plugin-react-swc' : '@vitejs/plugin-react'
}
