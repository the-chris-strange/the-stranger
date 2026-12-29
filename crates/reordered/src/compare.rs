//! String and value comparison.

use std::cmp::Ordering;

use icu_collator::options::{CollatorOptions, Strength};
use icu_collator::preferences::CollationNumericOrdering;
use icu_collator::{Collator, CollatorBorrowed, CollatorPreferences};
use icu_locale_core::Locale;

use crate::Error;
use crate::options::{SortOrder, SortType};
use crate::value::Value;

/// How to compare two strings.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Comparison {
    pub case_sensitive: bool,
    pub order: SortOrder,
    pub sort_type: SortType,
}

/// The collators for one locale, built once because every collection in a document needs them.
#[derive(Debug)]
pub(crate) struct Collators {
    locale: CollatorBorrowed<'static>,
    locale_ignoring_case: CollatorBorrowed<'static>,
    natural: CollatorBorrowed<'static>,
    natural_ignoring_case: CollatorBorrowed<'static>,
}

impl Collators {
    pub(crate) fn new(locale: Option<&str>) -> Result<Self, Error> {
        let name = locale.unwrap_or("und");
        let invalid = || Error::InvalidLocale(name.to_owned());
        let locale: Locale = name.parse().map_err(|_| invalid())?;
        let build = |numeric: bool, strength: Strength| {
            let mut preferences = CollatorPreferences::from(&locale);
            preferences.numeric_ordering = Some(if numeric {
                CollationNumericOrdering::True
            } else {
                CollationNumericOrdering::False
            });
            let mut options = CollatorOptions::default();
            options.strength = Some(strength);
            Collator::try_new(preferences, options).map_err(|_| invalid())
        };
        Ok(Self {
            locale: build(false, Strength::Tertiary)?,
            locale_ignoring_case: build(false, Strength::Secondary)?,
            natural: build(true, Strength::Tertiary)?,
            natural_ignoring_case: build(true, Strength::Secondary)?,
        })
    }

    pub(crate) fn compare_strings(&self, how: Comparison, a: &str, b: &str) -> Ordering {
        let collator = match (how.sort_type, how.case_sensitive) {
            (SortType::Lexical, true) => {
                return directed(how.order, a.encode_utf16().cmp(b.encode_utf16()));
            }
            (SortType::Lexical, false) => {
                let (a, b) = (a.to_lowercase(), b.to_lowercase());
                return directed(how.order, a.encode_utf16().cmp(b.encode_utf16()));
            }
            (SortType::Locale, true) => &self.locale,
            (SortType::Locale, false) => &self.locale_ignoring_case,
            (SortType::Natural, true) => &self.natural,
            (SortType::Natural, false) => &self.natural_ignoring_case,
        };
        directed(how.order, collator.compare(a, b))
    }

    /// Compare by type, then by value. `None` is a missing property, which follows `null`.
    pub(crate) fn compare_values(
        &self,
        how: Comparison,
        a: Option<&Value>,
        b: Option<&Value>,
    ) -> Ordering {
        match (a, b) {
            (Some(Value::Number(a)), Some(Value::Number(b))) => {
                directed(how.order, compare_numbers(*a, *b))
            }
            (Some(Value::Bool(a)), Some(Value::Bool(b))) => directed(how.order, a.cmp(b)),
            (Some(Value::String(a)), Some(Value::String(b))) => self.compare_strings(how, a, b),
            _ => directed(how.order, type_rank(a).cmp(&type_rank(b))),
        }
    }
}

/// Numeric order with `NaN` last, since sorting needs a total order.
fn compare_numbers(a: f64, b: f64) -> Ordering {
    a.partial_cmp(&b)
        .unwrap_or_else(|| a.is_nan().cmp(&b.is_nan()))
}

pub(crate) fn directed(order: SortOrder, ordering: Ordering) -> Ordering {
    match order {
        SortOrder::Asc => ordering,
        SortOrder::Desc => ordering.reverse(),
    }
}

fn type_rank(value: Option<&Value>) -> u8 {
    match value {
        Some(Value::Null) => 0,
        None => 1,
        Some(Value::Bool(_)) => 2,
        Some(Value::Number(_)) => 3,
        Some(Value::String(_)) => 4,
        Some(Value::Array(_)) => 5,
        Some(Value::Object(_)) => 6,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranks_values_by_type() {
        let collators = Collators::new(None).unwrap();
        let how = Comparison {
            case_sensitive: true,
            order: SortOrder::Asc,
            sort_type: SortType::Locale,
        };
        let ascending = [
            Some(Value::Null),
            None,
            Some(Value::Bool(false)),
            Some(Value::Bool(true)),
            Some(Value::Number(2.0)),
            Some(Value::Number(10.0)),
            Some(Value::Number(f64::NAN)),
            Some(Value::String("1".into())),
            Some(Value::Array(vec![])),
            Some(Value::Object(vec![])),
        ];
        for (i, a) in ascending.iter().enumerate() {
            for (j, b) in ascending.iter().enumerate() {
                assert_eq!(
                    collators.compare_values(how, a.as_ref(), b.as_ref()),
                    i.cmp(&j)
                );
            }
        }
    }

    #[test]
    fn uses_the_requested_locale() {
        let how = Comparison {
            case_sensitive: true,
            order: SortOrder::Asc,
            sort_type: SortType::Locale,
        };
        let compare = |locale| {
            Collators::new(locale)
                .unwrap()
                .compare_strings(how, "ä", "z")
        };
        assert_eq!(compare(None), Ordering::Less);
        assert_eq!(compare(Some("sv")), Ordering::Greater);
        assert!(Collators::new(Some("not a locale")).is_err());
    }
}
