import { describe, expect, it } from 'vitest'

import { buildNamedOrderRanks, resolveObjectKeyOptions, sortValue } from './core.js'

describe('document sorting', () => {
  it('sorts nested keys and arrays without mutating the input', () => {
    const nested = Object.freeze({ z: 1, a: 2 })
    const values = Object.freeze(['b', 'a'])
    const input = Object.freeze({ z: nested, a: values })
    const output = sortValue(input)
    expect(Object.keys(output)).toStrictEqual(['a', 'z'])
    expect(Object.keys(output.z)).toStrictEqual(['a', 'z'])
    expect(output.a).toStrictEqual(['a', 'b'])
    expect(output).not.toBe(input)
    expect(output.z).not.toBe(nested)
    expect(output.a).not.toBe(values)
    expect(Object.keys(input)).toStrictEqual(['z', 'a'])
    expect(values).toStrictEqual(['b', 'a'])
  })

  it('preserves own __proto__ keys without changing object prototypes', () => {
    const input = JSON.parse('{"z":1,"__proto__":{"polluted":true},"a":2}') as Record<
      string,
      unknown
    >
    const output = sortValue(input)
    expect(Object.hasOwn(output, '__proto__')).toBe(true)
    expect(output['__proto__']).toStrictEqual({ polluted: true })
    expect(Object.getPrototypeOf(output)).toBe(Object.prototype)
    expect(Object.hasOwn(Object.prototype, 'polluted')).toBe(false)
  })
})

it('resolves default named-order ranks without requiring a named order', () => {
  expect(buildNamedOrderRanks(resolveObjectKeyOptions([], {})).rankByKey.size).toBe(0)
})
