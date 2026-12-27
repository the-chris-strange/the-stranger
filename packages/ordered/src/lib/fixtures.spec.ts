import { readFileSync } from 'node:fs'
import { join } from 'node:path'

import { describe, expect, it } from 'vitest'
import { parse, stringify } from 'yaml'

import type { PathSegment } from './path.js'
import type { SortOptions } from './types.js'

import { sortValue } from './core.js'
import { sortJsonString } from './json.js'
import { sortFrontmatter } from './markdown.js'
import { sortPackageJson } from './package-json.js'
import { matchesPattern } from './path.js'
import { sortYamlString } from './yaml.js'

// The Rust crate in crates/reordered runs the same cases.
function loadFixtures<T>(name: string): T[] {
  const file = join(import.meta.dirname, '../../fixtures', name)
  // JSON cannot hold regular expressions, so fixtures write them as objects.
  const revive = (_key: string, value: unknown): unknown =>
    value !== null && typeof value === 'object' && 'regex' in value
      ? toRegExp(value as RegexFixture)
      : value
  return JSON.parse(readFileSync(file, 'utf8'), revive) as T[]
}

function toRegExp({ flags, regex }: RegexFixture): RegExp {
  return new RegExp(regex, flags)
}

interface PackageJsonFixture {
  expected: unknown
  input: unknown
  name: string
  sortOrder?: string[]
}

interface PathFixture {
  matches: boolean
  path: PathSegment[]
  pattern: string | RegExp
}

interface RegexFixture {
  regex: string
  flags?: string
}

interface TextFixture {
  expected: string
  input: string
  name: string
  options: SortOptions
}

interface ValueFixture {
  expected: unknown
  input: unknown
  name: string
  options: SortOptions
}

describe('fixtures shared with the Rust crate', () => {
  it.each(loadFixtures<ValueFixture>('values.json'))(
    'sorts values: $name',
    ({ expected, input, options }) => {
      // Compare text, because key order does not affect object equality.
      expect(JSON.stringify(sortValue(input, options))).toBe(JSON.stringify(expected))
      expect(sortJsonString(JSON.stringify(input), { ...options, indent: 0 })).toBe(
        JSON.stringify(expected),
      )
    },
  )

  it.each(loadFixtures<ValueFixture>('values.json'))(
    'sorts YAML: $name',
    ({ expected, input, options }) => {
      expect(parse(sortYamlString(stringify(input), options))).toStrictEqual(expected)
    },
  )

  it.each(loadFixtures<TextFixture>('yaml.json'))(
    'sorts YAML text: $name',
    ({ expected, input, options }) => {
      // The Rust crate keeps text as written, without the spaces that `yaml` adds.
      const added = /(?<=\[) | (?=\])| $/gm
      expect(sortYamlString(input, options).replaceAll(added, '')).toBe(expected)
    },
  )

  it.each(loadFixtures<Omit<TextFixture, 'options'>>('yaml-wrapped.json'))(
    'wraps YAML strings: $name',
    ({ expected, input }) => {
      expect(sortYamlString(input)).toBe(expected)
    },
  )

  it.each(loadFixtures<TextFixture>('frontmatter.json'))(
    'sorts frontmatter: $name',
    ({ expected, input, options }) => {
      expect(sortFrontmatter(input, options)).toBe(expected)
    },
  )

  it.each(loadFixtures<PackageJsonFixture>('package-json.json'))(
    'sorts package.json: $name',
    ({ expected, input, sortOrder }) => {
      // This directory has no Yarn or pnpm files.
      const output = sortPackageJson(input, { cwd: import.meta.dirname, sortOrder })
      expect(JSON.stringify(output)).toBe(JSON.stringify(expected))
    },
  )

  it.each(loadFixtures<PathFixture>('paths.json'))(
    'matches $pattern against $path: $matches',
    ({ matches, path, pattern }) => {
      expect(matchesPattern(pattern, path)).toBe(matches)
    },
  )

  it.each(loadFixtures<string>('invalid-json.json'))('rejects JSON %j', input => {
    expect(() => sortJsonString(input)).toThrow(SyntaxError)
  })

  it.each(loadFixtures<string>('invalid-yaml.json'))('rejects YAML %j', input => {
    expect(() => sortYamlString(input)).toThrow()
  })

  it.each(loadFixtures<string>('invalid-patterns.json'))(
    'rejects pattern %j',
    pattern => {
      expect(() => matchesPattern(pattern, [])).toThrow(/invalid pathPattern/i)
    },
  )
})
