//! Option resolution and ordering, shared by every document format.

use std::cmp::Ordering;
use std::collections::HashMap;

use crate::Error;
use crate::compare::{Collators, Comparison, directed};
use crate::options::{
    ArrayValueOverride, KeyOrder, NamedKey, ObjectKeyOverride, SortOptions, SortOrder, SortType,
};
use crate::path::{PathMatcher, PathSegment};
use crate::value::Value;

/// Sorts documents by a fixed set of rules.
///
/// Creating one validates the rules and prepares them, so reuse it across documents.
#[derive(Debug)]
pub struct Sorter {
    array_matchers: Vec<PathMatcher>,
    collators: Collators,
    object_matchers: Vec<PathMatcher>,
    options: SortOptions,
}

/// The rules for one object.
struct ObjectRules<'a> {
    comparison: Comparison,
    min_keys: usize,
    named: Option<&'a [NamedKey]>,
    preserve_unknown_keys: bool,
}

/// The rules for one array.
struct ArrayRules<'a> {
    comparison: Comparison,
    key: Option<&'a String>,
    keys: &'a [String],
    min_values: usize,
    priority: &'a [String],
    serialize: bool,
    sort_object_keys: bool,
}

impl Sorter {
    /// Validate options.
    ///
    /// # Errors
    ///
    /// Fails when a path pattern or the locale is invalid.
    pub fn new(options: SortOptions) -> Result<Self, Error> {
        let object_matchers = options.object_keys.overrides.iter();
        let array_matchers = options.array_values.overrides.iter();
        Ok(Self {
            array_matchers: array_matchers
                .map(|rule| PathMatcher::new(&rule.path_pattern))
                .collect::<Result<_, _>>()?,
            collators: Collators::new(options.locale.as_deref())?,
            object_matchers: object_matchers
                .map(|rule| PathMatcher::new(&rule.path_pattern))
                .collect::<Result<_, _>>()?,
            options,
        })
    }

    /// The width to rewrap YAML strings at, if they are to be rewrapped.
    #[cfg(feature = "yaml")]
    pub(crate) fn yaml_line_width(&self) -> Option<usize> {
        self.options.yaml_line_width.filter(|&width| width > 0)
    }

    /// The order to write an object's keys in, as positions in `keys`. `None` leaves it alone.
    pub(crate) fn object_order(&self, path: &[PathSegment], keys: &[String]) -> Option<Vec<usize>> {
        let rules = self.object_rules(path);
        if keys.len() < rules.min_keys {
            return None;
        }

        let mut ranks = HashMap::new();
        let mut comparison = rules.comparison;
        for (rank, named) in rules.named.unwrap_or_default().iter().enumerate() {
            match named {
                NamedKey::Key(key) => ranks.insert(key.as_str(), rank),
                NamedKey::WithSettings {
                    case_sensitive,
                    key,
                    order,
                    sort_type,
                } => {
                    comparison.case_sensitive = case_sensitive.unwrap_or(comparison.case_sensitive);
                    comparison.order = order.unwrap_or(comparison.order);
                    comparison.sort_type = sort_type.unwrap_or(comparison.sort_type);
                    ranks.insert(key.as_str(), rank)
                }
            };
        }
        let ranks: Vec<Option<usize>> = keys
            .iter()
            .map(|key| ranks.get(key.as_str()).copied())
            .collect();

        let mut positions: Vec<usize> = (0..keys.len()).collect();
        if rules.preserve_unknown_keys && rules.named.is_some() {
            move_named_keys(&mut positions, &ranks);
        } else {
            positions.sort_by(|&a, &b| match (ranks[a], ranks[b]) {
                (Some(a), Some(b)) => a.cmp(&b),
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                (None, None) => self
                    .collators
                    .compare_strings(comparison, &keys[a], &keys[b]),
            });
        }
        Some(positions)
    }

    /// The order to write an array's values in, as original positions. `None` leaves it alone.
    ///
    /// `values` is only called when the array is long enough to sort.
    pub(crate) fn array_order(
        &self,
        path: &[PathSegment],
        len: usize,
        values: impl FnOnce() -> Vec<Value>,
    ) -> Option<Vec<usize>> {
        let rules = self.array_rules(path);
        if len < rules.min_values {
            return None;
        }

        let values = values();
        let how = rules.comparison;
        let candidates: Vec<String> = rules
            .key
            .into_iter()
            .chain(rules.keys.iter().filter(|key| Some(*key) != rules.key))
            .cloned()
            .collect();
        let is_object = |index: usize| matches!(values[index], Value::Object(_));
        let serialized: Vec<Option<String>> = values
            .iter()
            .map(|value| {
                let compare_text =
                    matches!(value, Value::Object(_)) && candidates.is_empty() && rules.serialize;
                compare_text.then(|| value.to_json(rules.sort_object_keys))
            })
            .collect();
        let priority_of = |value: Option<&Value>| match value {
            Some(Value::String(text)) => rules.priority.iter().position(|first| first == text),
            _ => None,
        };
        let compare_values =
            |a: Option<&Value>, b: Option<&Value>| match (priority_of(a), priority_of(b)) {
                (Some(a), Some(b)) => a.cmp(&b),
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                (None, None) => self.collators.compare_values(how, a, b),
            };

        let mut positions: Vec<usize> = (0..values.len()).collect();
        // The sort is stable, so values that compare equal keep their written order.
        positions.sort_by(|&a, &b| match (is_object(a), is_object(b)) {
            (false, false) => compare_values(Some(&values[a]), Some(&values[b])),
            (true, true) => match (&serialized[a], &serialized[b]) {
                (Some(a), Some(b)) => self.collators.compare_strings(how, a, b),
                _ if candidates.is_empty() => Ordering::Equal,
                _ => compare_values(
                    values[a].first_present(&candidates),
                    values[b].first_present(&candidates),
                ),
            },
            (a, b) => directed(how.order, a.cmp(&b)),
        });
        Some(positions)
    }

    fn object_rules(&self, path: &[PathSegment]) -> ObjectRules<'_> {
        let base = &self.options.object_keys;
        let mut rules = ObjectRules {
            comparison: Comparison {
                case_sensitive: base.case_sensitive.unwrap_or(true),
                order: base.order.unwrap_or(SortOrder::Asc),
                sort_type: base.sort_type.unwrap_or(SortType::Locale),
            },
            min_keys: base.min_keys.unwrap_or(2),
            named: None,
            preserve_unknown_keys: base.preserve_unknown_keys.unwrap_or(false),
        };
        for (matcher, rule) in self.object_matchers.iter().zip(&base.overrides) {
            if matcher.matches(path) {
                rules.apply(rule);
            }
        }
        rules
    }

    fn array_rules(&self, path: &[PathSegment]) -> ArrayRules<'_> {
        let base = &self.options.array_values;
        let mut rules = ArrayRules {
            comparison: Comparison {
                case_sensitive: base.case_sensitive.unwrap_or(true),
                order: base.order.unwrap_or(SortOrder::Asc),
                sort_type: base.sort_type.unwrap_or(SortType::Locale),
            },
            key: base.key.as_ref(),
            keys: base.keys.as_deref().unwrap_or_default(),
            min_values: base.min_values.unwrap_or(2),
            priority: base.priority.as_deref().unwrap_or_default(),
            serialize: base.serialize.unwrap_or(true),
            sort_object_keys: base.sort_object_keys_before_serialize.unwrap_or(true),
        };
        for (matcher, rule) in self.array_matchers.iter().zip(&base.overrides) {
            if matcher.matches(path) {
                rules.apply(rule);
            }
        }
        rules
    }
}

impl<'a> ObjectRules<'a> {
    fn apply(&mut self, rule: &'a ObjectKeyOverride) {
        match &rule.order {
            Some(KeyOrder::Named(named)) => self.named = Some(named),
            Some(KeyOrder::Direction(order)) => {
                self.comparison.order = *order;
                self.named = None;
            }
            None => {}
        }
        let how = &mut self.comparison;
        how.case_sensitive = rule.case_sensitive.unwrap_or(how.case_sensitive);
        how.sort_type = rule.sort_type.unwrap_or(how.sort_type);
        self.min_keys = rule.min_keys.unwrap_or(self.min_keys);
        self.preserve_unknown_keys = rule
            .preserve_unknown_keys
            .unwrap_or(self.preserve_unknown_keys);
    }
}

impl<'a> ArrayRules<'a> {
    fn apply(&mut self, rule: &'a ArrayValueOverride) {
        let how = &mut self.comparison;
        how.case_sensitive = rule.case_sensitive.unwrap_or(how.case_sensitive);
        how.order = rule.order.unwrap_or(how.order);
        how.sort_type = rule.sort_type.unwrap_or(how.sort_type);
        self.key = rule.key.as_ref().or(self.key);
        self.keys = rule.keys.as_deref().unwrap_or(self.keys);
        self.min_values = rule.min_values.unwrap_or(self.min_values);
        self.priority = rule.priority.as_deref().unwrap_or(self.priority);
        self.serialize = rule.serialize.unwrap_or(self.serialize);
        self.sort_object_keys = rule
            .sort_object_keys_before_serialize
            .unwrap_or(self.sort_object_keys);
    }
}

/// Move each out-of-order named key to just after the named key that should precede it.
///
/// This is how ESLint's named-key fixes behave. Swapping keys between fixed slots would instead
/// carry an unlisted key past both of them.
fn move_named_keys(positions: &mut [usize], ranks: &[Option<usize>]) {
    loop {
        let mut previous: Option<(usize, usize)> = None;
        let mut inversion = None;
        for (index, &position) in positions.iter().enumerate() {
            let Some(rank) = ranks[position] else {
                continue;
            };
            if let Some((before, _)) = previous.filter(|(_, before)| *before > rank) {
                inversion = Some((before, index));
                break;
            }
            previous = Some((index, rank));
        }
        let Some((from, to)) = inversion else {
            return;
        };
        positions[from..=to].rotate_left(1);
    }
}
