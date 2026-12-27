//! Node.js bindings for [`reordered`]. `src/index.ts` is the public API.

use std::path::Path;

use napi::bindgen_prelude::{Error, Result, Status, Utf16String};
use napi_derive::napi;

/// Sorts documents by a fixed set of rules.
#[napi]
pub struct Sorter(reordered::Sorter);

#[napi]
impl Sorter {
    /// Validate options, given in the crate's JSON format.
    #[napi(constructor, catch_unwind)]
    pub fn new(options: String) -> Result<Self> {
        let options = serde_json::from_str(&options)
            .map_err(|error| Error::new(Status::InvalidArg, format!("invalid options: {error}")))?;
        reordered::Sorter::new(options).map(Self).map_err(failure)
    }

    #[napi(catch_unwind)]
    pub fn frontmatter(&self, text: Utf16String) -> Result<String> {
        self.0.frontmatter(&decode(&text)?).map_err(failure)
    }

    #[napi(catch_unwind)]
    pub fn json(&self, text: Utf16String) -> Result<String> {
        self.0.json(&decode(&text)?).map_err(failure)
    }

    #[napi(catch_unwind)]
    pub fn jsonc(&self, text: Utf16String) -> Result<String> {
        self.0.jsonc(&decode(&text)?).map_err(failure)
    }

    #[napi(catch_unwind)]
    pub fn try_frontmatter(&self, text: Utf16String) -> Option<String> {
        self.0.try_frontmatter(&decode(&text).ok()?)
    }

    #[napi(catch_unwind)]
    pub fn yaml(&self, text: Utf16String) -> Result<String> {
        self.0.yaml(&decode(&text)?).map_err(failure)
    }
}

/// Sorts package.json files by the conventions of each field.
#[napi]
pub struct PackageJsonSorter(reordered::PackageJsonSorter);

#[napi]
impl PackageJsonSorter {
    #[napi(constructor, catch_unwind)]
    pub fn new(first: Vec<String>) -> Self {
        Self(reordered::PackageJsonSorter::new(first))
    }

    #[napi(catch_unwind)]
    pub fn sort(&self, text: Utf16String, directory: Option<String>) -> Result<String> {
        self.0
            .sort(&decode(&text)?, directory.as_deref().map(Path::new))
            .map_err(failure)
    }
}

/// Reject half surrogate pairs, which converting to `String` would silently replace.
fn decode(text: &Utf16String) -> Result<String> {
    String::from_utf16(text)
        .map_err(|_| Error::new(Status::InvalidArg, "text has half of a surrogate pair"))
}

fn failure(error: reordered::Error) -> Error {
    Error::new(Status::GenericFailure, error.to_string())
}
