export interface ArrayValueOptions extends BaseSortOptions {
  /**
   * Compare objects by this property, before trying `keys`.
   */
  key?: string
  /**
   * Compare objects by the first of these properties each one has.
   */
  keys?: string[]
  /**
   * Leave arrays with fewer values than this alone; defaults to 2.
   */
  minValues?: number
  /**
   * Strings to place before the remaining sorted array values.
   */
  priority?: string[]
  /**
   * Compare objects by their JSON text when no key is configured; defaults to true.
   */
  serialize?: boolean
  /**
   * Sort object keys before comparing JSON text; defaults to true.
   */
  sortObjectKeysBeforeSerialize?: boolean
}

export interface ArrayValueOverride extends ArrayValueOptions {
  pathPattern: string | RegExp
}

export interface BaseSortOptions {
  caseSensitive?: boolean
  order?: SortOrder
  /**
   * String comparison mode; defaults to locale collation.
   */
  sortType?: SortType
}

/**
 * Pin a property and optionally update comparison settings for unlisted keys.
 */
export interface NamedKeyOrderItem extends BaseSortOptions {
  key: string
}

export interface ObjectKeyOptions extends BaseSortOptions {
  /**
   * Leave objects with fewer keys than this alone; defaults to 2.
   */
  minKeys?: number
  /**
   * With a named order, move only the named keys and leave the others in place.
   */
  preserveUnknownKeys?: boolean
}

export type ObjectKeyOrderEntry = string | NamedKeyOrderItem

export interface ObjectKeyOverride extends Omit<ObjectKeyOptions, 'order'> {
  pathPattern: string | RegExp
  order?: ObjectKeyOrderEntry[] | SortOrder
}

export interface SortOptions {
  /**
   * BCP 47 locale for `locale` and `natural` comparison; defaults to the Unicode root order.
   */
  locale?: string
  arrayValues?: ArrayValueOptions & {
    overrides?: ArrayValueOverride[]
  }
  objectKeys?: ObjectKeyOptions & {
    overrides?: ObjectKeyOverride[]
  }
  /**
   * Rewrap YAML strings longer than this many characters, as `sortYamlString` in
   * `@the-stranger/ordered` does at 80. Unset or 0 keeps the wrapping as written.
   */
  yamlLineWidth?: number
}

export type SortOrder = 'asc' | 'desc'

export type SortType = 'lexical' | 'locale' | 'natural'
