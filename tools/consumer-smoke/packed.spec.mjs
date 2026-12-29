import { execFile } from 'node:child_process'
import { mkdtemp, readdir, readFile, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { promisify } from 'node:util'

import { expect, it } from 'vitest'

const execute = promisify(execFile)
const root = resolve(import.meta.dirname, '../..')
const readJson = async file => JSON.parse(await readFile(file, 'utf8'))

it('installs and loads the public package tarballs in an isolated consumer', async () => {
  const cwd = await mkdtemp(join(tmpdir(), 'stranger-packed-consumer-'))
  try {
    const dependencies = {}
    const overrides = {}
    const packageDirs = await readdir(join(root, 'packages'), { withFileTypes: true })
    for (const entry of packageDirs.filter(entry => entry.isDirectory())) {
      const packageRoot = join(root, 'packages', entry.name)
      const manifest = await readJson(join(packageRoot, 'package.json'))
      if (manifest.private) continue
      const tarball = join(cwd, `${entry.name}.tgz`)
      await execute('pnpm', ['pack', '--out', tarball], { cwd: packageRoot })
      const { stdout: content } = await execute('tar', ['-tzf', tarball])
      expect(content.split('\n')).toContain('package/LICENSE')
      if (entry.name === 'ordered') {
        expect(content.split('\n')).toContain('package/docs/THIRD_PARTY_NOTICES.md')
      }
      const { stdout } = await execute('tar', ['-xOf', tarball, 'package/package.json'])
      const packed = JSON.parse(stdout)
      const fields = ['dependencies', 'optionalDependencies', 'peerDependencies']
      for (const field of fields) {
        for (const [name, range] of Object.entries(manifest[field] ?? {})) {
          if (!range.startsWith('workspace:')) continue
          const local = await readJson(
            join(root, 'packages', name.split('/', 2)[1], 'package.json'),
          )
          expect(packed[field][name]).toBe(
            range === 'workspace:^' ? `^${local.version}` : local.version,
          )
        }
      }
      dependencies[manifest.name] = `file:./${entry.name}.tgz`
      overrides[manifest.name] = dependencies[manifest.name]
    }
    for (const peer of [
      '@nx/devkit',
      '@nx/js',
      'eslint',
      'jest',
      'nx',
      'prettier',
      'vite',
      'vitest',
    ]) {
      dependencies[peer] = (
        await readJson(join(root, 'node_modules', peer, 'package.json'))
      ).version
    }
    await writeFile(
      join(cwd, 'package.json'),
      JSON.stringify({
        dependencies,
        name: 'stranger-packed-consumer',
        private: true,
        type: 'module',
      }),
    )
    await writeFile(
      join(cwd, 'pnpm-workspace.yaml'),
      JSON.stringify({ autoInstallPeers: false, overrides }),
    )
    await execute('pnpm', ['install', '--ignore-scripts', '--prefer-offline'], {
      cwd,
      timeout: 180000,
    })
    const env = { ...process.env, NX_DAEMON: 'false', NX_NO_CLOUD: 'true' }
    await execute(
      process.execPath,
      [
        '--input-type=module',
        '--eval',
        `
      import assert from 'node:assert/strict'
      import { readFileSync } from 'node:fs'
      import { createRequire } from 'node:module'
      import { fileURLToPath, pathToFileURL } from 'node:url'
      import { sortJsonString } from '@the-stranger/ordered'
      assert.deepEqual(Object.keys(JSON.parse(sortJsonString('{"b":1,"a":2}'))), ['a','b'])
      for (const name of ['ordered/package-json', 'prettier-plugin', 'prettier-plugin/config',
        'prettier-plugin/sorting-config', 'eslint-config', 'eslint-plugin', 'eslint-utils', 'yarn-config']) {
        await import('@the-stranger/' + name)
      }
      const require = createRequire(import.meta.url)
      const manifest = require.resolve('@the-stranger/nx-plugin/package.json')
      const nxPlugin = require(manifest)
      const collections = new URL(nxPlugin.generators, pathToFileURL(manifest))
      const { generators } = JSON.parse(readFileSync(collections, 'utf8'))
      const generator = generators['cspell-config']
      const generate = require(fileURLToPath(new URL(generator.factory + '.js', collections))).default
      assert.ok(JSON.parse(readFileSync(new URL(generator.schema, collections), 'utf8')))
      const { createTreeWithEmptyWorkspace } = require('@nx/devkit/testing')
      const { addProjectConfiguration } = require('@nx/devkit')
      const tree = createTreeWithEmptyWorkspace()
      addProjectConfiguration(tree, 'sample', { root: 'sample', projectType: 'library', targets: {} })
      await generate(tree, { project: 'sample', skipFormat: true })
      assert.ok(tree.exists('sample/cspell.config.yaml'))
      const eslintConfig = generators['eslint-config']
      const generateEslint = require(fileURLToPath(new URL(eslintConfig.factory + '.js', collections))).default
      await generateEslint(tree, { skipFormat: true })
      const { version } = JSON.parse(readFileSync('node_modules/@the-stranger/eslint-config/package.json', 'utf8'))
      assert.equal(JSON.parse(tree.read('package.json', 'utf8')).devDependencies['@the-stranger/eslint-config'], '^' + version)
    `,
      ],
      { cwd, env },
    )
    const { stdout } = await execute('pnpm', ['exec', 'chaotic', '--help'], {
      cwd,
      env,
    })
    expect(stdout).toContain('USAGE')
  } finally {
    await rm(cwd, { force: true, recursive: true })
  }
}, 210000)
