import {
  type ConfigWithExtends,
  FilePatterns,
  getFilePatterns,
  namer,
} from '@the-stranger/eslint-utils'
import * as globalsModule from 'globals'

import type { ConfigOptions } from './options.js'

const globals = globalsModule.default ?? globalsModule

export function configureJs({ js }: ConfigOptions['source']): ConfigWithExtends[] {
  if (!Object.values(js).includes(true)) {
    return []
  }

  return [
    {
      files: getFilePatterns(FilePatterns.js),
      languageOptions: {
        globals: {
          ...(js.browser ? globals.browser : {}),
          ...(js.node ? globals.node : {}),
        },
      },
      name: namer('javascript/base'),
      rules: {
        'no-array-constructor': 'error',
        'no-unused-expressions': 'error',
        'no-unused-vars': 'error',
      },
    },
  ]
}
