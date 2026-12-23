#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]
// Ordering has no callers when every document format is turned off.
#![cfg_attr(not(feature = "json"), allow(dead_code))]

mod compare;
mod error;
#[cfg(feature = "json")]
mod json;
pub mod options;
mod path;
mod sorter;
mod value;

pub use error::Error;
pub use options::SortOptions;
pub use path::{PathMatcher, PathSegment};
pub use sorter::Sorter;
