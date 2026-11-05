export function finalizePublishManifest<T extends object>(manifest: T): T {
  const values = manifest as JsonObject
  for (const field of ['executors', 'generators'] as const) {
    const value = values[field]
    if (typeof value === 'string' && !value.startsWith('./dist/')) {
      values[field] = `./dist/${value.replace(/^\.\//, '')}`
    }
  }

  return manifest
}

type JsonObject = Record<string, unknown>
