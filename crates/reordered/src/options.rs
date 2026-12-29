//! Sorting options, mirroring the TypeScript `SortOptions` type.
//!
//! With the `serde` feature these read the same camelCase JSON the TypeScript package accepts.
//! Regular expressions, which JSON cannot hold, are written as `{ "regex": "^jobs", "flags": "i" }`.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// Rules for sorting object keys and array values.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(Deserialize, Serialize))]
#[cfg_attr(
    feature = "serde",
    serde(default, deny_unknown_fields, rename_all = "camelCase")
)]
pub struct SortOptions {
    pub array_values: ArrayValueOptions,
    /// BCP 47 locale for [`SortType::Locale`] and [`SortType::Natural`], such as `"sv"`.
    ///
    /// Defaults to the locale-independent Unicode root order so that output does not depend on
    /// the machine. It never reads the system locale.
    pub locale: Option<String>,
    pub object_keys: ObjectKeyOptions,
    /// Rewrap YAML strings longer than this many characters, as the TypeScript package does at 80.
    ///
    /// Plain, quoted and folded (`>`) strings are rewrapped, and shorter ones that span several
    /// lines are joined. Keys and literal (`|`) strings are not changed, and no value changes. A
    /// line can be longer than this, because the indentation before a key is not counted and
    /// plain text only breaks at spaces. Unset or 0 keeps the wrapping as written.
    pub yaml_line_width: Option<usize>,
}

/// Default rules for object keys, with per-path overrides applied in order.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(Deserialize, Serialize))]
#[cfg_attr(
    feature = "serde",
    serde(default, deny_unknown_fields, rename_all = "camelCase")
)]
pub struct ObjectKeyOptions {
    /// Defaults to `true`.
    pub case_sensitive: Option<bool>,
    /// Leave objects with fewer keys than this alone. Defaults to 2.
    pub min_keys: Option<usize>,
    /// Defaults to ascending.
    pub order: Option<SortOrder>,
    pub overrides: Vec<ObjectKeyOverride>,
    /// With a named order, move only the named keys and leave the others in place.
    pub preserve_unknown_keys: Option<bool>,
    /// Defaults to [`SortType::Locale`].
    pub sort_type: Option<SortType>,
}

/// Object-key rules for matching paths. Unset fields keep the value resolved so far.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(Deserialize, Serialize))]
#[cfg_attr(
    feature = "serde",
    serde(deny_unknown_fields, rename_all = "camelCase")
)]
pub struct ObjectKeyOverride {
    #[cfg_attr(feature = "serde", serde(default))]
    pub case_sensitive: Option<bool>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub min_keys: Option<usize>,
    /// A direction, which clears an earlier named order, or a list of keys to place first.
    #[cfg_attr(feature = "serde", serde(default))]
    pub order: Option<KeyOrder>,
    pub path_pattern: PathPattern,
    #[cfg_attr(feature = "serde", serde(default))]
    pub preserve_unknown_keys: Option<bool>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub sort_type: Option<SortType>,
}

/// Default rules for array values, with per-path overrides applied in order.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(Deserialize, Serialize))]
#[cfg_attr(
    feature = "serde",
    serde(default, deny_unknown_fields, rename_all = "camelCase")
)]
pub struct ArrayValueOptions {
    /// Defaults to `true`.
    pub case_sensitive: Option<bool>,
    /// Compare objects by this property, before trying `keys`.
    pub key: Option<String>,
    /// Compare objects by the first of these properties each one has.
    pub keys: Option<Vec<String>>,
    /// Leave arrays with fewer values than this alone. Defaults to 2.
    pub min_values: Option<usize>,
    /// Defaults to ascending.
    pub order: Option<SortOrder>,
    pub overrides: Vec<ArrayValueOverride>,
    /// Strings to place before the sorted remainder.
    pub priority: Option<Vec<String>>,
    /// Compare objects by their JSON text when no key is configured. Defaults to `true`.
    pub serialize: Option<bool>,
    /// Sort object keys before comparing JSON text. Defaults to `true`.
    pub sort_object_keys_before_serialize: Option<bool>,
    /// Defaults to [`SortType::Locale`].
    pub sort_type: Option<SortType>,
}

/// Array rules for matching paths. Unset fields keep the value resolved so far.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(Deserialize, Serialize))]
#[cfg_attr(
    feature = "serde",
    serde(deny_unknown_fields, rename_all = "camelCase")
)]
pub struct ArrayValueOverride {
    #[cfg_attr(feature = "serde", serde(default))]
    pub case_sensitive: Option<bool>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub key: Option<String>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub keys: Option<Vec<String>>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub min_values: Option<usize>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub order: Option<SortOrder>,
    pub path_pattern: PathPattern,
    #[cfg_attr(feature = "serde", serde(default))]
    pub priority: Option<Vec<String>>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub serialize: Option<bool>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub sort_object_keys_before_serialize: Option<bool>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub sort_type: Option<SortType>,
}

/// Sort direction.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[cfg_attr(feature = "serde", derive(Deserialize, Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub enum SortOrder {
    #[default]
    Asc,
    Desc,
}

/// How strings are compared.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[cfg_attr(feature = "serde", derive(Deserialize, Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub enum SortType {
    /// UTF-16 code-unit order, as JavaScript compares strings.
    Lexical,
    /// Unicode collation.
    #[default]
    Locale,
    /// Unicode collation with numeric segments, so `item2` comes before `item10`.
    Natural,
}

/// The order an override gives to object keys.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Deserialize, Serialize))]
#[cfg_attr(feature = "serde", serde(untagged))]
pub enum KeyOrder {
    Direction(SortOrder),
    Named(Vec<NamedKey>),
}

/// A key pinned by a named order.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Deserialize, Serialize))]
#[cfg_attr(feature = "serde", serde(untagged))]
pub enum NamedKey {
    Key(String),
    /// Pins a key and changes how unlisted keys compare. Later entries win.
    #[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
    WithSettings {
        #[cfg_attr(feature = "serde", serde(default))]
        case_sensitive: Option<bool>,
        key: String,
        #[cfg_attr(feature = "serde", serde(default))]
        order: Option<SortOrder>,
        #[cfg_attr(feature = "serde", serde(default))]
        sort_type: Option<SortType>,
    },
}

impl From<&str> for NamedKey {
    fn from(key: &str) -> Self {
        Self::Key(key.to_owned())
    }
}

/// Selects the paths an override applies to.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Deserialize, Serialize))]
#[cfg_attr(feature = "serde", serde(untagged))]
pub enum PathPattern {
    /// Dotted properties, bracketed indices and wildcards, such as `users[*].name`. An empty
    /// pattern is the root and `**` spans any number of segments.
    Glob(String),
    /// A JavaScript regular expression, tested against paths such as `jobs["build-test"].steps[0]`.
    Regex {
        #[cfg_attr(feature = "serde", serde(rename = "regex"))]
        source: String,
        /// JavaScript flags. `d`, `g` and `y` are accepted and have no effect.
        #[cfg_attr(feature = "serde", serde(default))]
        flags: String,
    },
}

impl Default for PathPattern {
    /// Matches the root.
    fn default() -> Self {
        Self::Glob(String::new())
    }
}

impl From<&str> for PathPattern {
    fn from(pattern: &str) -> Self {
        Self::Glob(pattern.to_owned())
    }
}
