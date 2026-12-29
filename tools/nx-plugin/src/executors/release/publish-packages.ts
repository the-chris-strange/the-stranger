import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

import { logger } from '@nx/devkit'

const registry = 'https://registry.npmjs.org/'
const registryArgs = ['--registry', registry, `--@the-stranger:registry=${registry}`]
const dependencyFields = [
  'dependencies',
  'optionalDependencies',
  'peerDependencies',
] as const

export async function publishPackages(
  root: string,
  projects: string[],
  { dryRun, oidc }: { dryRun: boolean; oidc: boolean },
): Promise<void> {
  if (
    oidc &&
    (process.env['GITHUB_ACTIONS'] !== 'true' ||
      process.env['GITHUB_REF'] !== 'refs/heads/main')
  ) {
    throw new Error('OIDC publishing requires GitHub Actions on main.')
  }
  const packages = new Map<string, Package>()
  for (const entry of readdirSync(join(root, 'packages'), { withFileTypes: true })) {
    if (!entry.isDirectory()) continue
    const directory = join(root, 'packages', entry.name)
    const manifest = readManifest(join(directory, 'package.json'))
    if (!manifest.private)
      packages.set(entry.name, { directory, manifest, project: entry.name })
  }
  const versions = new Map(
    Array.from(packages.values(), ({ manifest }) => [manifest.name, manifest.version]),
  )
  const selected = orderPackages(
    [...new Set(projects)].map(project => {
      const pkg = packages.get(project)
      if (!pkg) throw new Error(`Unknown public project: ${project}`)
      return pkg
    }),
  )

  if (!dryRun) {
    if (command('git', ['status', '--porcelain'], root).trim()) {
      throw new Error('Publish from a clean checkout of the release commit.')
    }
    if (!oidc) requireHostedChecks(root)
  }
  for (const { directory } of selected) {
    rmSync(join(directory, 'dist'), { force: true, recursive: true })
  }
  const destination = mkdtempSync(join(tmpdir(), 'stranger-release-'))
  try {
    command(
      'pnpm',
      [
        'nx',
        'run-many',
        '-t',
        'build',
        '--skipNxCache',
        '-p',
        ...selected.map(pkg => pkg.project),
      ],
      root,
    )
    const artifacts = selected.map(pkg => {
      const { directory, manifest, project } = pkg
      const spec = `${manifest.name}@${manifest.version}`
      if (!existsSync(join(directory, 'dist')))
        throw new Error(`Build output is missing for ${spec}.`)
      const tarball = join(destination, `${project}.tgz`)
      command('pnpm', ['pack', '--out', tarball], directory)
      const packed = JSON.parse(
        command('tar', ['-xOf', tarball, 'package/package.json'], root),
      ) as Manifest
      if (
        packed.name !== manifest.name ||
        packed.version !== manifest.version ||
        packed.private
      ) {
        throw new Error(`Packed manifest does not match ${spec}.`)
      }
      const dependencies = new Set<string>()
      for (const field of dependencyFields) {
        for (const [name, version] of Object.entries(manifest[field] ?? {})) {
          if (!version.startsWith('workspace:')) continue
          const resolved = packed[field]?.[name]
          const workspaceVersion = versions.get(name)
          const expected =
            version === 'workspace:^' ? `^${workspaceVersion}` : workspaceVersion
          if (!workspaceVersion || resolved !== expected) {
            throw new Error(
              `Packed workspace dependency ${name} for ${spec} must resolve to the workspace version.`,
            )
          }
          dependencies.add(`${name}@${workspaceVersion}`)
        }
      }
      const integrity = `sha512-${createHash('sha512').update(readFileSync(tarball)).digest('base64')}`
      const published = registryIntegrity(root, spec)
      if (published && published !== integrity)
        throw new Error(`Published integrity differs for ${spec}.`)
      const prerelease = manifest.version.split('+', 1)[0]?.includes('-')
      return { dependencies, integrity, prerelease, published, spec, tarball }
    })

    const selectedSpecs = new Set(artifacts.map(({ spec }) => spec))
    for (const { dependencies, spec } of artifacts) {
      for (const dependency of dependencies) {
        if (!selectedSpecs.has(dependency) && !registryIntegrity(root, dependency)) {
          throw new Error(
            `Required workspace version ${dependency} is unavailable for ${spec}.`,
          )
        }
      }
    }
    for (const { integrity, prerelease, published, spec, tarball } of artifacts) {
      if (published) {
        logger.info(`Already published ${spec} (${integrity}).`)
      } else if (dryRun) {
        logger.info(`Would publish ${spec} (${integrity}).`)
      } else {
        const env = {
          ...process.env,
          npm_config_otp: oidc ? undefined : await getOtp(),
        }
        try {
          command(
            'npm',
            [
              'publish',
              tarball,
              '--access',
              'public',
              '--ignore-scripts',
              ...registryArgs,
              ...(prerelease ? ['--tag', 'next'] : []),
            ],
            root,
            env,
          )
        } catch {
          throw new Error(
            `npm publish failed for ${spec}. Retry after checking the registry status.`,
          )
        }
        if (registryIntegrity(root, spec) !== integrity) {
          throw new Error(`Could not confirm the published artifact for ${spec}.`)
        }
        logger.info(`Published ${spec} (${integrity}).`)
      }
    }
  } finally {
    rmSync(destination, { force: true, recursive: true })
  }
}

function command(file: string, args: string[], cwd: string, env = process.env): string {
  return execFileSync(file, args, {
    cwd,
    encoding: 'utf8',
    env,
    stdio: ['ignore', 'pipe', 'pipe'],
  })
}

async function getOtp(): Promise<string> {
  const account = process.env['OP_ACCOUNT_NAME']?.trim()
  if (!account)
    throw new Error('Set OP_ACCOUNT_NAME to your 1Password desktop account name.')
  const { default: sdk } = await import('@1password/sdk')
  let otp: string
  try {
    const client = await sdk.createClient({
      auth: new sdk.DesktopAuth(account),
      integrationName: '@the-stranger/npm-auth',
      integrationVersion: 'v0.0.1',
    })
    otp = await client.secrets.resolve(
      process.env['OP_NPM_OTP_REFERENCE'] ??
        'op://Private/npm/one-time password?attribute=otp',
    )
  } catch {
    throw new Error('Could not resolve the npm OTP through 1Password Desktop.')
  }
  if (!/^\d{6}$/.test(otp))
    throw new Error('1Password did not return a six-digit npm OTP.')
  return otp
}

function orderPackages(selected: Package[]): Package[] {
  const remaining = new Map(selected.map(pkg => [pkg.manifest.name, pkg]))
  const ordered: Package[] = []
  while (remaining.size) {
    const next = selected.find(
      pkg =>
        remaining.has(pkg.manifest.name) &&
        workspaceDependencyNames(pkg.manifest).every(name => !remaining.has(name)),
    )
    if (!next)
      throw new Error('Selected packages contain a workspace dependency cycle.')
    ordered.push(next)
    remaining.delete(next.manifest.name)
  }
  return ordered
}

function readManifest(path: string): Manifest {
  return JSON.parse(readFileSync(path, 'utf8')) as Manifest
}

function registryIntegrity(root: string, spec: string): string | undefined {
  try {
    const output = command(
      'npm',
      ['view', spec, 'dist.integrity', '--json', '--prefer-online', ...registryArgs],
      root,
    )
    const integrity: unknown = JSON.parse(output || 'null')
    if (typeof integrity === 'string') return integrity
  } catch (error) {
    if (
      error &&
      typeof error === 'object' &&
      'stdout' in error &&
      typeof error.stdout === 'string'
    ) {
      try {
        const response = JSON.parse(error.stdout) as { error?: { code?: string } }
        if (response.error?.code === 'E404') return
      } catch {
        // Unexpected output is handled below.
      }
    }
  }
  throw new Error(`Could not verify npm registry integrity for ${spec}.`)
}

function requireHostedChecks(root: string): void {
  const commit = command('git', ['rev-parse', 'HEAD'], root).trim()
  let runs: unknown
  try {
    const result = command(
      'gh',
      [
        'run',
        'list',
        '--workflow',
        'ci.yml',
        '--commit',
        commit,
        '--status',
        'success',
        '--limit',
        '1',
        '--json',
        'conclusion',
      ],
      root,
    )
    runs = JSON.parse(result)
  } catch {
    throw new Error(
      'Could not verify hosted CI. Sign in to GitHub CLI before publishing.',
    )
  }
  if (!Array.isArray(runs) || runs.length === 0) {
    throw new Error(
      'The release commit needs a successful Node.js CI run before publishing.',
    )
  }
}

function workspaceDependencyNames(manifest: Manifest): string[] {
  return dependencyFields.flatMap(field =>
    Object.entries(manifest[field] ?? {})
      .filter(([, version]) => version.startsWith('workspace:'))
      .map(([name]) => name),
  )
}

interface Manifest {
  name: string
  version: string
  dependencies?: Record<string, string>
  optionalDependencies?: Record<string, string>
  peerDependencies?: Record<string, string>
  private?: boolean
}

interface Package {
  directory: string
  manifest: Manifest
  project: string
}
