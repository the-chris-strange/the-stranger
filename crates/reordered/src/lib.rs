#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]
// Ordering has no callers when every document format is turned off.
#![cfg_attr(not(any(feature = "json", feature = "yaml")), allow(dead_code))]

mod compare;
mod error;
#[cfg(feature = "frontmatter")]
mod frontmatter;
#[cfg(feature = "json")]
mod json;
pub mod options;
#[cfg(feature = "package-json")]
mod package_json;
mod path;
mod sorter;
mod value;
#[cfg(feature = "yaml")]
mod yaml;

pub use error::Error;
pub use options::SortOptions;
#[cfg(feature = "package-json")]
pub use package_json::{PACKAGE_JSON_ORDER, PackageJsonSorter};
pub use path::{PathMatcher, PathSegment};
pub use sorter::Sorter;
