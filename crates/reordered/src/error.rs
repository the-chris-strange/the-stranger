use std::fmt;

/// Why options were rejected or a document could not be sorted.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum Error {
    /// `locale` is not a BCP 47 locale the collator supports.
    InvalidLocale(String),
    /// A path pattern is malformed, or is not a valid JavaScript regular expression.
    InvalidPathPattern { message: String, pattern: String },
    /// The document is malformed.
    Parse(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLocale(locale) => write!(f, "invalid locale: {locale}"),
            Self::InvalidPathPattern { message, pattern } => {
                write!(f, "invalid path pattern `{pattern}`: {message}")
            }
            Self::Parse(message) => write!(f, "cannot parse document: {message}"),
        }
    }
}

impl std::error::Error for Error {}
