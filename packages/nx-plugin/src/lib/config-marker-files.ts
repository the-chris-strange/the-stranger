const scriptExtensions = ['js', 'cjs', 'mjs', 'ts', 'cts', 'mts'] as const
const stylelintExtensions = ['js', 'cjs', 'mjs', 'ts'] as const
const dataExtensions = ['json', 'jsonc', 'yaml', 'yml'] as const

const cspellMarkers = [
  ...withExtensions('cspell', dataExtensions),
  ...withExtensions('.cspell', ['json', 'jsonc']),
  'cSpell.json',
  '.cSpell.json',
  ...withExtensions('cspell.config', [...dataExtensions, 'toml', ...scriptExtensions]),
  ...withExtensions('.cspell.config', [...dataExtensions, 'toml', ...scriptExtensions]),
] as const
const viteMarkers = withExtensions('vite.config', scriptExtensions)

/**
 * Common configuration files for various tools.
 */
export const markerFiles = {
  /**
   * Common configuration files for [Biome](https://biomejs.dev).
   */
  biome: ['biome.json', 'biome.jsonc', '.biome.json', '.biome.jsonc'],
  /**
   * Common configuration files for [Bun](https://bun.sh).
   */
  bun: ['bun.lock', 'bun.lockb', 'bunfig.toml'],
  /**
   * Common configuration files for [commitlint](https://commitlint.js.org).
   */
  commitlint: [
    ...withExtensions('commitlint.config', scriptExtensions),
    '.commitlintrc',
    ...withExtensions('.commitlintrc', ['json', 'yaml', 'yml', ...scriptExtensions]),
  ],
  /**
   * Common configuration files for [CSpell](https://cspell.org).
   */
  cspell: [
    ...cspellMarkers,
    // CSpell doesn't look for these in `.config`.
    '.cspell.yaml',
    '.cspell.yml',
    ...cspellMarkers.map(file => `.config/${file}` as const),
    '.vscode/cspell.json',
    '.vscode/cSpell.json',
    '.vscode/.cspell.json',
  ],
  /**
   * Common configuration files for [Cypress](https://www.cypress.io).
   */
  cypress: ['cypress.config.ts'],
  /**
   * Common configuration files for [dprint](https://dprint.dev).
   */
  dprint: ['dprint.toml', '.dprint.toml'],
  /**
   * Common configuration files for [ESLint](https://eslint.org).
   */
  eslint: withExtensions('eslint.config', scriptExtensions),
  /**
   * Common configuration files for [Jest](https://jestjs.io).
   */
  jest: [
    ...withExtensions('jest.config', ['js', 'cjs', 'mjs', 'ts', 'cts', 'json']),
    'jest.preset.cjs',
    'jest.preset.js',
    'jest.preset.ts',
  ],
  /**
   * Common configuration files for [markdownlint](https://github.co/DavidAnson/markdownlint).
   */
  markdownlint: ['.markdownlint-cli2.yaml', '.markdownlintrc'],
  /**
   * Common lockfiles for [npm](https://docs.npmjs.com). `.npmrc` is excluded because pnpm also reads it.
   */
  npm: ['package-lock.json', 'npm-shrinkwrap.json'],
  /**
   * Common configuration files for [Nx](https://nx.dev).
   */
  nx: ['nx.json', 'project.json', '.nxignore'],
  /**
   * Common configuration files for [Oxfmt](https://oxc.rs/docs/guide/usage/formatter).
   */
  oxfmt: ['.oxfmtrc.json', '.oxfmtrc.jsonc', 'oxfmt.config.ts', 'oxfmt.config.mts'],
  /**
   * Common configuration files for [Oxlint](https://oxc.rs/docs/guide/usage/linter).
   */
  oxlint: [
    '.oxlintrc.json',
    '.oxlintrc.jsonc',
    'oxlint.config.ts',
    'oxlint.config.mts',
  ],
  /**
   * Common configuration files for [Playwright](https://playwright.dev).
   */
  playwright: withExtensions('playwright.config', scriptExtensions),
  /**
   * Common configuration files for [pnpm](https://pnpm.io).
   */
  pnpm: ['pnpm-lock.yaml', 'pnpm-workspace.yaml'],
  /**
   * Common configuration files for [Prettier](https://prettier.io).
   */
  prettier: [
    ...withExtensions('prettier.config', scriptExtensions),
    '.prettierrc',
    ...withExtensions('.prettierrc', [
      'json',
      'json5',
      'toml',
      'yaml',
      'yml',
      ...scriptExtensions,
    ]),
  ],
  /**
   * Common configuration files for [Rollup](https://rollupjs.org).
   */
  rollup: withExtensions('rollup.config', ['js', 'cjs', 'mjs', 'ts']),
  /**
   * Common configuration files for [rumdl](https://rumdl.dev).
   */
  rumdl: ['rumdl.toml', '.rumdl.toml'],
  /**
   * Common configuration files for [SST](https://sst.dev).
   */
  sst: ['sst.config.ts'],
  /**
   * Common configuration files for [Storybook](https://storybook.js.org).
   */
  storybook: withExtensions('.storybook/main', [...scriptExtensions, 'jsx', 'tsx']),
  /**
   * Common configuration files for [Stylelint](https://stylelint.io).
   */
  stylelint: [
    ...withExtensions('stylelint.config', stylelintExtensions),
    '.stylelintrc',
    ...withExtensions('.stylelintrc', ['json', 'yaml', 'yml', ...stylelintExtensions]),
    '.config/stylelintrc',
    ...withExtensions('.config/stylelintrc', [
      'json',
      'yaml',
      'yml',
      ...stylelintExtensions,
    ]),
  ],
  /**
   * Common configuration files for [swc](https://swc.rs).
   */
  swc: ['.swcrc'],
  /**
   * Common configuration files for [tsdown](https://tsdown.dev).
   */
  tsdown: withExtensions('tsdown.config', [...scriptExtensions, 'json']),
  /**
   * Common configuration files for [Vite](https://vite.dev).
   */
  vite: viteMarkers,
  /**
   * Common configuration files for [Vitest](https://vitest.dev).
   */
  vitest: [
    ...withExtensions('vitest.config', scriptExtensions),
    'vitest.workspace.mts',
    'vitest.workspace.ts',
    ...viteMarkers,
  ],
  /**
   * Common configuration files for [Yarn](https://yarnpkg.com).
   */
  yarn: ['yarn.lock', '.yarnrc.yml', 'yarn.config.cjs', 'yarn.config.js'],
} as const

export const {
  biome,
  bun,
  commitlint,
  cspell,
  cypress,
  dprint,
  eslint,
  jest,
  markdownlint,
  npm,
  nx,
  oxfmt,
  oxlint,
  playwright,
  pnpm,
  prettier,
  rollup,
  rumdl,
  sst,
  storybook,
  stylelint,
  swc,
  tsdown,
  vite,
  vitest,
  yarn,
} = markerFiles

export default markerFiles

function withExtensions<const Name extends string, const Extension extends string>(
  name: Name,
  extensions: readonly Extension[],
) {
  return extensions.map(extension => `${name}.${extension}` as const)
}
