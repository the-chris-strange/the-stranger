import { NX_VERSION } from '@nx/devkit'
import { describe, expect, it } from 'vitest'

import { getDefaultVersion } from './default-versions'

describe('getDefaultVersion', () => {
  it.each(['nx', '@nx/eslint-plugin', '@nx/vitest'])(
    'matches %s to the installed Nx version',
    name => {
      expect(getDefaultVersion(name)).toBe(NX_VERSION)
    },
  )

  it("uses the plugin's own peer range for the ESLint config", () => {
    // Packing replaces this specifier. The consumer smoke test covers the result.
    expect(getDefaultVersion('@the-stranger/eslint-config')).toBe('workspace:^')
  })

  it('returns undefined for an unknown package', () => {
    expect(getDefaultVersion('unknown')).toBeUndefined()
  })
})
