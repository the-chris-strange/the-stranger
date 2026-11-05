import { createRequire } from 'node:module'

import {
  type ConfigOptions,
  type Options,
  configure,
} from '@the-stranger/eslint-config'

import type { Config } from 'eslint/config'

import { disableTypeCheckedConfig } from './disable-type-checked.js'
import { disableExcept } from './utils/options.js'

function hasNxPlugin(): boolean {
  try {
    createRequire(import.meta.url).resolve('@nx/eslint-plugin')
    return true
  } catch (error) {
    if (
      error &&
      typeof error === 'object' &&
      'code' in error &&
      error.code === 'MODULE_NOT_FOUND'
    )
      return false
    throw error
  }
}

const recommendedSourceOptions = {
  agentSkills: true,
  js: {
    browser: true,
    node: true,
  },
  jsdoc: true,
  node: true,
  promise: true,
  react: {
    astro: false,
    typeChecked: false,
    typescript: false,
  },
  regexp: true,
  sort: true,
  ts: {
    strict: false,
    typeChecked: true,
    typescript: true,
  },
  unicorn: true,
} satisfies ConfigOptions['source']

const recommendedReactOptions = {
  ...recommendedSourceOptions,
  react: {
    astro: true,
    typeChecked: true,
    typescript: true,
  },
} satisfies ConfigOptions['source']

const recommendedOptions = {
  json: { sort: true },
  nx: hasNxPlugin(),
  source: recommendedSourceOptions,
  tests: { unitTestRunner: 'vitest' },
  yaml: { sort: true },
} satisfies Options

export const configs: Record<
  | 'disableTypeChecked'
  | 'json'
  | 'recommended'
  | 'recommended/astro'
  | 'recommended/no-type-checked'
  | 'recommended/react'
  | 'recommended/strict'
  | 'standard'
  | 'standard/no-type-checked'
  | 'standard/strict'
  | 'tests/jest'
  | 'tests/vitest'
  | 'toml'
  | 'yaml',
  Config[]
> = {
  'disableTypeChecked': disableTypeCheckedConfig,
  'json': disableExcept({}, 'json'),
  'recommended': configure(recommendedOptions),
  'recommended/astro': configure({
    ...recommendedOptions,
    source: {
      ...recommendedSourceOptions,
      react: { astro: true, typeChecked: true, typescript: true },
    },
  }),
  'recommended/no-type-checked': configure({
    ...recommendedOptions,
    source: { ...recommendedSourceOptions, ts: { strict: false, typeChecked: false } },
  }),
  'recommended/react': configure({
    ...recommendedOptions,
    source: recommendedReactOptions,
  }),
  'recommended/strict': configure({
    ...recommendedOptions,
    source: { ts: { strict: true, typeChecked: true } },
  }),
  'standard': configure(),
  'standard/no-type-checked': configure({
    source: { ts: { strict: false, typeChecked: false } },
  }),
  'standard/strict': configure({
    source: { ts: { strict: true, typeChecked: true } },
  }),
  'tests/jest': disableExcept({ tests: { unitTestRunner: 'jest' } }, 'tests'),
  'tests/vitest': disableExcept({ tests: { unitTestRunner: 'vitest' } }, 'tests'),
  'toml': disableExcept({}, 'toml'),
  'yaml': disableExcept({}, 'yaml'),
} as const
