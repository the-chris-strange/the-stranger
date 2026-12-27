import { types } from 'node:util'

import type { SortOptions } from './types.js'

import native from '../native/bindings.cjs'

export type * from './types.js'

/**
 * Sorts package.json text by the conventions of each field.
 */
export class PackageJsonSorter {
  readonly #native: native.PackageJsonSorter

  /**
   * Create a sorter.
   * @param first fields to place before the default order
   */
  constructor(first: string[] = []) {
    this.#native = new native.PackageJsonSorter(first)
  }

  /**
   * Sort a manifest without reformatting it.
   * @param text standard JSON
   * @param directory where to look for Yarn and pnpm files when the manifest does not say which
   * package manager it uses; npm is assumed without one
   * @returns the sorted text
   */
  sort(text: string, directory?: string): string {
    return this.#native.sort(text, directory)
  }
}

/**
 * Sorts documents by a fixed set of rules, moving text without reformatting it.
 *
 * Creating one validates its rules, so reuse it across documents.
 */
export class Sorter {
  readonly #native: native.Sorter

  constructor(options: SortOptions = {}) {
    this.#native = new native.Sorter(JSON.stringify(options, serializeOption))
  }

  /**
   * Sort the YAML frontmatter of a Markdown document, leaving its body alone.
   * @param text the Markdown document
   * @returns the sorted text
   */
  frontmatter(text: string): string {
    return this.#native.frontmatter(text)
  }

  /**
   * Sort standard JSON.
   * @param text the JSON document
   * @returns the sorted text
   */
  json(text: string): string {
    return this.#native.json(text)
  }

  /**
   * Sort JSON that may have comments, trailing commas or JSON5 syntax.
   * @param text the JSON document
   * @returns the sorted text
   */
  jsonc(text: string): string {
    return this.#native.jsonc(text)
  }

  /**
   * Sort frontmatter like `frontmatter`, but return nothing when it is invalid.
   *
   * A document without frontmatter is not invalid, and is returned as it is.
   * @param text the Markdown document
   * @returns the sorted text, or `undefined` for invalid frontmatter or text that is not valid
   * Unicode
   */
  tryFrontmatter(text: string): string | undefined {
    return this.#native.tryFrontmatter(text) ?? undefined
  }

  /**
   * Sort every document in a YAML file.
   * @param text the YAML file
   * @returns the sorted text
   */
  yaml(text: string): string {
    return this.#native.yaml(text)
  }
}

/**
 * Write values that JSON cannot hold in the form the crate reads.
 * @param key the option's name
 * @param value the option's value
 * @returns the value to serialize
 */
function serializeOption(key: string, value: unknown): unknown {
  if (types.isRegExp(value)) {
    return { flags: value.flags, regex: value.source }
  }
  if (typeof value === 'number' && !Number.isFinite(value)) {
    // JSON.stringify would write null, which means unset.
    throw new TypeError(`Invalid ${key}: ${value}`)
  }
  return value
}
