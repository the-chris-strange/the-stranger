import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

import { describe, expect, expectTypeOf, it } from 'vitest'

import type * as ordered from '@the-stranger/ordered'

import type { SortOptions } from './index.js'

import { PackageJsonSorter, Sorter } from './index.js'

// The Rust crate and the TypeScript package run the same cases.
function loadFixtures<T>(name: string): T[] {
  const file = join(import.meta.dirname, '../../ordered/fixtures', name)
  const revive = (_key: string, value: unknown): unknown => {
    if (value !== null && typeof value === 'object' && 'regex' in value) {
      const { flags, regex } = value as { flags?: string; regex: string }
      return new RegExp(regex, flags)
    }
    return value
  }
  return JSON.parse(readFileSync(file, 'utf8'), revive) as T[]
}

interface Fixture<T> {
  expected: T
  input: T
  name: string
  options: SortOptions
  sortOrder?: string[]
}

// Rules written for the TypeScript package also work here, except for one with no effect.
type Ordered = Required<ordered.SortOptions>
expectTypeOf<Omit<Ordered, 'objectKeys'>>().toExtend<SortOptions>()
expectTypeOf<
  Omit<Ordered['objectKeys'], 'allowLineSeparatedGroups' | 'overrides'>
>().toExtend<SortOptions['objectKeys']>()

describe('Sorter', () => {
  it.each(loadFixtures<Fixture<unknown>>('values.json'))(
    'sorts JSON: $name',
    ({ expected, input, options }) => {
      const sorter = new Sorter(options)
      expect(sorter.json(JSON.stringify(input))).toBe(JSON.stringify(expected))
      expect(sorter.jsonc(JSON.stringify(input))).toBe(JSON.stringify(expected))
    },
  )

  it.each(loadFixtures<Fixture<string>>('yaml.json'))(
    'sorts YAML: $name',
    ({ expected, input, options }) => {
      expect(new Sorter(options).yaml(input)).toBe(expected)
    },
  )

  it.each(loadFixtures<Fixture<string>>('yaml-wrapped.json'))(
    'wraps YAML strings: $name',
    ({ expected, input }) => {
      expect(new Sorter({ yamlLineWidth: 80 }).yaml(input)).toBe(expected)
    },
  )

  it.each(loadFixtures<Fixture<string>>('frontmatter.json'))(
    'sorts frontmatter: $name',
    ({ expected, input, options }) => {
      expect(new Sorter(options).frontmatter(input)).toBe(expected)
    },
  )

  it('keeps comments and formatting', () => {
    expect(new Sorter().jsonc('{\n    b: 1, // one\n    a: [2,1],\n}\n')).toBe(
      '{\n    a: [1,2],\n    b: 1, // one\n}\n',
    )
  })

  it('rejects invalid options', () => {
    const overrides = [{ pathPattern: 'a[' }]
    expect(() => new Sorter({ objectKeys: { overrides } })).toThrow(
      'invalid path pattern `a[`',
    )
    expect(() => new Sorter({ objectKeys: { minKeys: Infinity } })).toThrow(
      new TypeError('Invalid minKeys: Infinity'),
    )
    expect(() => new Sorter({ unknown: true } as SortOptions)).toThrow(
      'invalid options: unknown field `unknown`',
    )
  })

  it('rejects malformed documents', () => {
    const sorter = new Sorter()
    expect(() => sorter.json('{')).toThrow('cannot parse document')
    expect(() => sorter.yaml('a: [')).toThrow('cannot parse document')
    // Converting this to UTF-8 would silently change it.
    expect(() => sorter.jsonc(`["${'😀'.charAt(0)}"]`)).toThrow('surrogate pair')
  })

  it('returns nothing for invalid frontmatter with tryFrontmatter', () => {
    const sorter = new Sorter()
    const invalid = '---\na: 1\na: 2\n---\nbody\n'
    expect(() => sorter.frontmatter(invalid)).toThrow('cannot parse document')
    expect(sorter.tryFrontmatter(invalid)).toBeUndefined()
    expect(sorter.tryFrontmatter('😀'.charAt(0))).toBeUndefined()
    expect(sorter.tryFrontmatter('---\nb: 1\na: 2\n---\nbody\n')).toBe(
      '---\na: 2\nb: 1\n---\nbody\n',
    )
    expect(sorter.tryFrontmatter('body\n')).toBe('body\n')
  })
})

describe('PackageJsonSorter', () => {
  it.each(loadFixtures<Fixture<unknown>>('package-json.json'))(
    'sorts package.json: $name',
    ({ expected, input, sortOrder }) => {
      expect(new PackageJsonSorter(sortOrder).sort(JSON.stringify(input))).toBe(
        JSON.stringify(expected),
      )
    },
  )

  it('looks for a package manager in the given directory', () => {
    const directory = mkdtempSync(join(tmpdir(), 'reordered-'))
    const text = '{"dependencies":{"a_b":"1","a-b":"1","aB":"1","aa":"1"}}'
    try {
      const sorter = new PackageJsonSorter()
      expect(sorter.sort(text, directory)).toBe(sorter.sort(text))
      writeFileSync(join(directory, 'yarn.lock'), '')
      expect(sorter.sort(text, directory)).not.toBe(sorter.sort(text))
    } finally {
      rmSync(directory, { recursive: true })
    }
  })
})
