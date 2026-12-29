import { existsSync, readdirSync, readFileSync, realpathSync } from 'node:fs'
import { createRequire } from 'node:module'
import { dirname, join } from 'node:path'
import { pathToFileURL } from 'node:url'

import { describe, expect, it } from 'vitest'

import { markerFiles } from './config-marker-files'

/**
 * Compare the marker files with the filenames that the installed tools search for.
 *
 * Most tools don't export their list, so some of these read internal files. If a tool
 * upgrade breaks how a list is found, rather than the list itself, update that test.
 */
describe('marker files match the installed tools', () => {
  it('commitlint', () => {
    const root = packageRoot('@commitlint/cli', '@commitlint/load')
    const source = readFileSync(join(root, 'lib/utils/load-config.js'), 'utf8')
    const files = Array.from(
      source.matchAll(/`(\.?)\$\{moduleName\}(rc|\.config)(\.\w+)?`/g),
      ([, dot, type, extension = '']) => `${dot}commitlint${type}${extension}`,
    )

    expect(markerFiles.commitlint.toSorted()).toStrictEqual(files.toSorted())
  })

  it('cspell', async () => {
    const root = packageRoot('cspell', 'cspell-lib')
    const { defaultConfigFilenames } = (await import(
      pathToFileURL(join(root, 'dist/lib/index.js')).href
    )) as { defaultConfigFilenames: string[] }

    expect(markerFiles.cspell.toSorted()).toStrictEqual(
      defaultConfigFilenames.filter(file => file !== 'package.json').toSorted(),
    )
  })

  it('eslint', () => {
    const source = readFileSync(
      join(packageRoot('eslint'), 'lib/config/config-loader.js'),
      'utf8',
    )

    expect(markerFiles.eslint.toSorted()).toStrictEqual(
      readArray(source, 'FLAT_CONFIG_FILENAMES').toSorted(),
    )
  })

  it('jest', () => {
    const root = packageRoot('jest', '@jest/core', 'jest-config')
    const { constants } = createRequire(__filename)(root) as {
      constants: { JEST_CONFIG_BASE_NAME: string; JEST_CONFIG_EXT_ORDER: string[] }
    }

    // Presets are an Nx convention.
    expect(
      markerFiles.jest.filter(file => !file.startsWith('jest.preset.')).toSorted(),
    ).toStrictEqual(
      constants.JEST_CONFIG_EXT_ORDER.map(
        extension => constants.JEST_CONFIG_BASE_NAME + extension,
      ).toSorted(),
    )
  })

  it('oxfmt', () => {
    // Oxfmt isn't installed here, but Nx keeps the list of files that it searches for.
    const source = readFileSync(
      join(packageRoot('nx'), 'dist/src/utils/formatters/oxfmt.js'),
      'utf8',
    )

    expect(markerFiles.oxfmt.toSorted()).toStrictEqual(
      readArray(source, 'exports.oxfmtConfigFiles').toSorted(),
    )
  })

  it('prettier', () => {
    const source = readFileSync(join(packageRoot('prettier'), 'index.mjs'), 'utf8')
    const files = Array.from(
      source.matchAll(/^ {2}"(\.prettierrc(?:\.\w+)?|prettier\.config\.\w+)",?$/gm),
      ([, file]) => file,
    )

    expect(markerFiles.prettier.toSorted()).toStrictEqual(files.toSorted())
  })

  it('vite', () => {
    const source = readChunk('vite', 'dist/node/chunks', 'const DEFAULT_CONFIG_FILES =')

    expect(markerFiles.vite.toSorted()).toStrictEqual(
      readArray(source, 'const DEFAULT_CONFIG_FILES').toSorted(),
    )
  })

  it('vitest', () => {
    const source = readChunk('vitest', 'dist/chunks', 'const CONFIG_NAMES =')
    const extensions = readArray(source, 'const CONFIG_EXTENSIONS')
    const files = readArray(source, 'const CONFIG_NAMES').flatMap(name =>
      extensions.map(extension => name + extension),
    )

    // Vitest no longer reads workspace files, but a generator migrates them.
    expect(
      markerFiles.vitest
        .filter(file => !file.startsWith('vitest.workspace.'))
        .toSorted(),
    ).toStrictEqual(files.toSorted())
  })
})

/**
 * Find the directory of an installed package, without relying on its `exports`.
 * @param names the package name, preceded by the packages that lead to it if it is a transitive dependency
 * @returns the path to the package
 */
function packageRoot(...names: string[]) {
  let from = __filename

  for (const name of names) {
    const require = createRequire(from)
    const manifest = require.resolve
      .paths(name)
      ?.map(path => join(path, name, 'package.json'))
      .find(path => existsSync(path))

    if (!manifest) {
      throw new Error(`Could not find ${name} from ${from}`)
    }

    from = realpathSync(manifest)
  }

  return dirname(from)
}

/**
 * Read a string array from a tool's source code.
 * @param source the source code
 * @param name the name that the array is assigned to
 * @returns the strings in the array
 */
function readArray(source: string, name: string) {
  const [, rest = ''] = source.split(`${name} = [`, 2)
  const [items = ''] = rest.split(']', 1)

  return Array.from(items.matchAll(/["']([^"']+)["']/g), ([, item]) => item)
}

function readChunk(name: string, directory: string, text: string) {
  const root = join(packageRoot(name), directory)
  const sources = readdirSync(root)
    .filter(file => file.endsWith('.js'))
    .map(file => readFileSync(join(root, file), 'utf8'))

  return sources.find(source => source.includes(text)) ?? ''
}
