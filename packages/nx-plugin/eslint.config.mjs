import { defineConfig } from 'eslint/config'
import * as jsoncParser from 'jsonc-eslint-parser'

import baseConfig, { SOURCE_FILES, TEST_FILES } from '../../eslint.config.mjs'

export default defineConfig(
  ...baseConfig,

  {
    files: ['**/*.json'],
    languageOptions: { parser: jsoncParser },
    rules: {
      '@nx/dependency-checks': [
        'error',
        {
          // Nx is the plugin host, even though runtime imports use devkit. Generated projects use the ESLint config.
          ignoredDependencies: ['nx', '@the-stranger/eslint-config'],
          checkVersionMismatches: false,
          ignoredFiles: [
            '{projectRoot}/eslint.config.{ts,js,cjs,mjs}',
            '{projectRoot}/src/**/*.spec.{ts,js,tsx,jsx}',
            '{projectRoot}/vite.config.{js,ts,mjs,mts}',
            '{projectRoot}/vitest.config.{js,ts,mjs,mts}',
          ],
          runtimeHelpers: ['tslib'],
        },
      ],
    },
  },

  {
    files: SOURCE_FILES,
    rules: {
      'unicorn/prefer-module': 'off',
    },
  },

  {
    files: ['package.json', 'generators.json', 'executors.json'],
    languageOptions: { parser: jsoncParser },
    rules: {
      '@nx/nx-plugin-checks': 'error',
    },
  },

  {
    files: [TEST_FILES, 'src/test/**/*.ts'],
    rules: {
      '@typescript-eslint/no-empty-interface': 'off',
      '@typescript-eslint/no-empty-object-type': 'off',
      '@typescript-eslint/no-unsafe-assignment': 'off',
      'unicorn/require-array-sort-compare': 'off',
    },
  },
)
