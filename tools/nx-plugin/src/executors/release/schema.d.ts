export interface ReleaseExecutorSchema {
  dryRun?: boolean
  firstRelease?: boolean
  groups?: string[]
  oidc?: boolean
  preid?: string
  projects?: string[]
  publish?: boolean
  specifier?: string
  verbose?: boolean
}
