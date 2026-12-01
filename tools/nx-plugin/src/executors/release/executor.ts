import { type PromiseExecutor, logger } from '@nx/devkit'
import { releaseVersion } from 'nx/release'

import type { ReleaseExecutorSchema } from './schema'

import { publishPackages } from './publish-packages'

const runExecutor: PromiseExecutor<ReleaseExecutorSchema> = async (
  options,
  context,
) => {
  const { oidc, publish, ...versionOptions } = options

  try {
    if (options.groups?.length && options.projects?.length) {
      throw new Error('The groups and projects options are mutually exclusive.')
    }
    if (publish) {
      if (
        !options.projects?.length ||
        options.groups?.length ||
        options.firstRelease ||
        options.specifier ||
        options.preid
      ) {
        throw new Error(
          'Publishing requires explicit projects and uses versions from their manifests.',
        )
      }
      await publishPackages(context.root, options.projects, {
        dryRun: options.dryRun ?? false,
        oidc: oidc ?? false,
      })
    } else {
      if (oidc) throw new Error('OIDC is only available when publishing.')
      await releaseVersion(versionOptions)
    }
    return { success: true }
  } catch (error) {
    logger.error(error instanceof Error ? error.message : 'Release failed.')
    return { success: false }
  }
}

export default runExecutor
