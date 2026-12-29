import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { basename, join } from 'node:path'

import { type ExecutorContext, logger } from '@nx/devkit'
import { releaseVersion } from 'nx/release'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import executor from './executor'

const { createClient, resolve } = vi.hoisted(() => ({
  createClient: vi.fn(),
  resolve: vi.fn(),
}))

vi.mock(import('node:child_process'), () => ({ execFileSync: vi.fn() }))
vi.mock(import('nx/release'), () => ({ releaseVersion: vi.fn() }))
vi.mock(import('@1password/sdk'), async importOriginal => {
  const { default: original } = await importOriginal()
  return { default: { ...original, createClient } }
})

const ordered = '@the-stranger/ordered@0.0.1'
const chaotic = '@the-stranger/chaotic@0.0.1'
const manifests = {
  chaotic: {
    dependencies: { '@the-stranger/ordered': 'workspace:*' },
    name: '@the-stranger/chaotic',
    version: '0.0.1',
  },
  ordered: { name: '@the-stranger/ordered', version: '0.0.1' },
}
const digest = (project: string) =>
  `sha512-${createHash('sha512').update(project).digest('base64')}`
const published = new Map<string, string>()
const uploads: { otp?: string; project: string }[] = []
let root: string
let fail: string | undefined
let ciPassed: boolean
let packedRange: string

describe('release executor', () => {
  beforeEach(() => {
    vi.clearAllMocks()
    vi.stubEnv('OP_ACCOUNT_NAME', 'test-account')
    vi.stubEnv('GITHUB_ACTIONS', '')
    vi.stubEnv('GITHUB_REF', '')
    vi.stubEnv('npm_config_otp', undefined)
    vi.spyOn(logger, 'error').mockReturnValue(undefined)
    root = mkdtempSync(join(tmpdir(), 'stranger-release-test-'))
    for (const [name, manifest] of Object.entries(manifests)) {
      const directory = join(root, 'packages', name)
      mkdirSync(directory, { recursive: true })
      writeFileSync(join(directory, 'package.json'), JSON.stringify(manifest))
    }
    published.clear()
    uploads.length = 0
    fail = undefined
    ciPassed = true
    packedRange = '0.0.1'
    createClient.mockResolvedValue({ secrets: { resolve } })
    resolve.mockResolvedValue('012345')

    vi.mocked(execFileSync).mockImplementation((file, args, options) => {
      if (file === 'git') return args?.[0] === 'rev-parse' ? 'test-commit' : ''
      if (file === 'gh') return ciPassed ? '[{"conclusion":"success"}]' : '[]'
      if (file === 'pnpm' && args?.[0] === 'nx') {
        for (const project of args.slice(args.indexOf('-p') + 1)) {
          mkdirSync(join(root, 'packages', project, 'dist'))
        }
        return ''
      }
      if (file === 'pnpm' && args?.[0] === 'pack') {
        const tarball = args[2]
        writeFileSync(tarball, basename(tarball, '.tgz'))
        return ''
      }
      if (file === 'tar') {
        const project = basename(args![1], '.tgz')
        return JSON.stringify(
          project === 'ordered'
            ? manifests.ordered
            : {
                ...manifests.chaotic,
                dependencies: { '@the-stranger/ordered': packedRange },
              },
        )
      }
      if (file === 'npm' && args?.[0] === 'view') {
        const integrity = published.get(args[1])
        if (integrity) return JSON.stringify(integrity)
        throw Object.assign(new Error('Missing'), {
          stdout: '{"error":{"code":"E404"}}',
        })
      }
      if (file === 'npm' && args?.[0] === 'publish') {
        const project = basename(args[1], '.tgz')
        if (project === fail) throw new Error('Simulated publish failure')
        const otp =
          options && 'env' in options ? options.env?.['npm_config_otp'] : undefined
        uploads.push({ otp, project })
        published.set(project === 'ordered' ? ordered : chaotic, digest(project))
        return ''
      }
      throw new Error(`Unexpected command: ${file}`)
    })
  })

  afterEach(() => {
    vi.unstubAllEnvs()
    vi.restoreAllMocks()
    rmSync(root, { force: true, recursive: true })
  })

  const run = async (options: Parameters<typeof executor>[0]) =>
    executor(options, { root } as ExecutorContext)
  const selection = { projects: ['chaotic', 'ordered'], publish: true }

  it('previews Nx versions without invoking the publisher or SDK', async () => {
    await expect(run({ dryRun: true })).resolves.toStrictEqual({ success: true })
    expect(releaseVersion).toHaveBeenCalledWith({ dryRun: true })
    expect(execFileSync).not.toHaveBeenCalled()
    expect(createClient).not.toHaveBeenCalled()
  })

  it('previews packed versions without uploading or asking 1Password', async () => {
    await expect(run({ ...selection, dryRun: true })).resolves.toStrictEqual({
      success: true,
    })
    expect(uploads).toStrictEqual([])
    expect(createClient).not.toHaveBeenCalled()
  })

  it('publishes in dependency order with a fresh string OTP for each upload', async () => {
    await expect(run(selection)).resolves.toStrictEqual({ success: true })
    expect(uploads).toStrictEqual([
      { otp: '012345', project: 'ordered' },
      { otp: '012345', project: 'chaotic' },
    ])
    expect(resolve).toHaveBeenCalledTimes(2)
  })

  it('blocks local publishing without successful hosted CI for the release commit', async () => {
    ciPassed = false
    await expect(run(selection)).resolves.toStrictEqual({ success: false })
    expect(uploads).toStrictEqual([])
    expect(createClient).not.toHaveBeenCalled()
  })

  it('stops when the desktop prompt is denied', async () => {
    createClient.mockRejectedValueOnce(new Error('Denied'))
    await expect(run(selection)).resolves.toStrictEqual({ success: false })
    expect(uploads).toStrictEqual([])
    expect(logger.error).toHaveBeenCalledWith(
      'Could not resolve the npm OTP through 1Password Desktop.',
    )
  })

  it('retries after a downstream npm failure without reuploading Ordered', async () => {
    fail = 'chaotic'
    await expect(run(selection)).resolves.toStrictEqual({ success: false })
    expect(uploads.map(item => item.project)).toStrictEqual(['ordered'])
    fail = undefined
    resolve.mockClear()
    await expect(run(selection)).resolves.toStrictEqual({ success: true })
    expect(uploads.map(item => item.project)).toStrictEqual(['ordered', 'chaotic'])
    expect(resolve).toHaveBeenCalledTimes(1)
  })

  it('rejects a published version with different artifact integrity', async () => {
    published.set(ordered, 'sha512-different')
    await expect(run(selection)).resolves.toStrictEqual({ success: false })
    expect(createClient).not.toHaveBeenCalled()
    expect(logger.error).toHaveBeenCalledWith(
      `Published integrity differs for ${ordered}.`,
    )
  })

  it('blocks a dependent when its required workspace version is missing', async () => {
    await expect(run({ ...selection, projects: ['chaotic'] })).resolves.toStrictEqual({
      success: false,
    })
    expect(createClient).not.toHaveBeenCalled()
    expect(logger.error).toHaveBeenCalledWith(
      `Required workspace version ${ordered} is unavailable for ${chaotic}.`,
    )
  })

  it.each([
    ['^0.0.1', true],
    ['0.0.1', false],
  ])('checks a caret workspace range packed as %s', async (range, success) => {
    packedRange = range
    writeFileSync(
      join(root, 'packages/chaotic/package.json'),
      JSON.stringify({
        ...manifests.chaotic,
        dependencies: { '@the-stranger/ordered': 'workspace:^' },
      }),
    )

    await expect(run(selection)).resolves.toStrictEqual({ success })
    expect(uploads).toHaveLength(success ? 2 : 0)
  })

  it('publishes in hosted OIDC mode without resolving an OTP', async () => {
    vi.stubEnv('GITHUB_ACTIONS', 'true')
    vi.stubEnv('GITHUB_REF', 'refs/heads/main')
    await expect(run({ ...selection, oidc: true })).resolves.toStrictEqual({
      success: true,
    })
    expect(uploads).toStrictEqual([
      { otp: undefined, project: 'ordered' },
      { otp: undefined, project: 'chaotic' },
    ])
    expect(createClient).not.toHaveBeenCalled()
  })
})
