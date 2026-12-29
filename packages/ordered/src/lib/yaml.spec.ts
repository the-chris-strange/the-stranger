import { describe, expect, it } from 'vitest'
import { parse } from 'yaml'

import { sortYamlString, sortYamlValue } from './yaml.js'

describe('YAML sorting', () => {
  it('sorts parsed values', () => {
    expect(Object.keys(sortYamlValue({ a: 2, z: 1 }))).toStrictEqual(['a', 'z'])
  })

  it('sorts nested mappings and sequences while retaining comments and styles', () => {
    const output = sortYamlString(
      '# document\nz: [b, a] # values\na:\n  z: 1 # last\n  a: 2\n',
    )
    expect(parse(output)).toStrictEqual({ a: { a: 2, z: 1 }, z: ['a', 'b'] })
    expect(output.indexOf('a:')).toBeLessThan(output.indexOf('z: [ a, b ]'))
    expect(output).toContain('# document')
    expect(output).toContain('# values')
    expect(output).toContain('# last')
  })
})

it('sorts YAML containing cyclic anchor references without changing the graph', () => {
  const output = sortYamlString('- &x {self: *x}\n- {a: 0}\n')
  const values = parse(output) as { a?: number; self?: unknown }[]
  const cyclic = values.find(value => Object.hasOwn(value, 'self'))
  expect(cyclic?.self).toBe(cyclic)
  expect(values.some(value => value.a === 0)).toBe(true)
})

it('retains repeated empty YAML sequence items with anchor constraints', () => {
  const input = '- &x value\n- *x\n-\n-\n'
  const output = sortYamlString(input)
  expect(parse(output)).toHaveLength(4)
  expect((parse(output) as unknown[]).filter(value => value === null)).toHaveLength(2)
})
