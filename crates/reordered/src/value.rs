//! The parsed values that array sorting compares, independent of document format.

use std::fmt::Write;

/// A value read from a document. Objects keep their written order and any duplicate keys.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Value {
    Array(Vec<Value>),
    Bool(bool),
    Null,
    Number(f64),
    Object(Vec<(String, Value)>),
    String(String),
}

impl Value {
    /// A property's value, if this is an object that has it. A repeated key takes its last value.
    #[cfg(feature = "package-json")]
    pub(crate) fn get(&self, key: &str) -> Option<&Value> {
        let Self::Object(entries) = self else {
            return None;
        };
        let (_, value) = entries.iter().rev().find(|(name, _)| name == key)?;
        Some(value)
    }

    /// Whether JavaScript treats this value as true in a condition.
    #[cfg(feature = "package-json")]
    pub(crate) fn is_truthy(&self) -> bool {
        match self {
            Self::Array(_) | Self::Object(_) => true,
            Self::Bool(value) => *value,
            Self::Null => false,
            Self::Number(value) => *value != 0.0 && !value.is_nan(),
            Self::String(value) => !value.is_empty(),
        }
    }

    /// The value of the first of `keys` this object has. A repeated key takes its last value.
    pub(crate) fn first_present(&self, keys: &[String]) -> Option<&Value> {
        let Self::Object(entries) = self else {
            return None;
        };
        keys.iter().find_map(|key| {
            let (_, value) = entries.iter().rev().find(|(name, _)| name == key)?;
            Some(value)
        })
    }

    /// The text JavaScript's `JSON.stringify` would produce, which objects are compared by.
    pub(crate) fn to_json(&self, sort_keys: bool) -> String {
        let mut text = String::new();
        self.write_json(&mut text, sort_keys);
        text
    }

    fn write_json(&self, text: &mut String, sort_keys: bool) {
        match self {
            Self::Null => text.push_str("null"),
            Self::Bool(value) => text.push_str(if *value { "true" } else { "false" }),
            Self::Number(value) if !value.is_finite() => text.push_str("null"),
            Self::Number(value) => text.push_str(ryu_js::Buffer::new().format(*value)),
            Self::String(value) => write_json_string(text, value),
            Self::Array(values) => {
                text.push('[');
                for (index, value) in values.iter().enumerate() {
                    if index > 0 {
                        text.push(',');
                    }
                    value.write_json(text, sort_keys);
                }
                text.push(']');
            }
            Self::Object(entries) => {
                text.push('{');
                for (index, (key, value)) in javascript_entries(entries, sort_keys)
                    .into_iter()
                    .enumerate()
                {
                    if index > 0 {
                        text.push(',');
                    }
                    write_json_string(text, key);
                    text.push(':');
                    value.write_json(text, sort_keys);
                }
                text.push('}');
            }
        }
    }
}

/// Entries as a JavaScript object enumerates them: array indices first in numeric order, then
/// names as first inserted, with a repeated key holding its last value.
fn javascript_entries(entries: &[(String, Value)], sort_keys: bool) -> Vec<(&str, &Value)> {
    let mut positions = std::collections::HashMap::new();
    let mut unique: Vec<(&str, &Value)> = Vec::with_capacity(entries.len());
    for (key, value) in entries {
        let position = *positions.entry(key.as_str()).or_insert(unique.len());
        if position == unique.len() {
            unique.push((key, value));
        } else {
            unique[position].1 = value;
        }
    }
    if sort_keys {
        unique.sort_by(|(a, _), (b, _)| a.encode_utf16().cmp(b.encode_utf16()));
    }
    // `None` would sort first, so names are ranked after every index.
    unique.sort_by_key(|(key, _)| array_index(key).map_or(u64::MAX, u64::from));
    unique
}

fn array_index(key: &str) -> Option<u32> {
    let index: u32 = key.parse().ok()?;
    (index != u32::MAX && index.to_string() == key).then_some(index)
}

/// Append a quoted string, escaped as `JSON.stringify` does.
pub(crate) fn write_json_string(text: &mut String, value: &str) {
    text.push('"');
    for c in value.chars() {
        match c {
            '"' => text.push_str("\\\""),
            '\\' => text.push_str("\\\\"),
            '\u{8}' => text.push_str("\\b"),
            '\u{c}' => text.push_str("\\f"),
            '\n' => text.push_str("\\n"),
            '\r' => text.push_str("\\r"),
            '\t' => text.push_str("\\t"),
            c if c < ' ' => {
                write!(text, "\\u{:04x}", u32::from(c)).expect("writing to a string cannot fail");
            }
            c => text.push(c),
        }
    }
    text.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_like_javascript() {
        let value = Value::Object(vec![
            ("b".into(), Value::Number(1e21)),
            ("10".into(), Value::Null),
            ("a".into(), Value::Number(0.1)),
            ("9".into(), Value::Number(-0.0)),
            ("b".into(), Value::String("\u{1}\"".into())),
            ("01".into(), Value::Number(f64::INFINITY)),
        ]);
        assert_eq!(
            value.to_json(false),
            r#"{"9":0,"10":null,"b":"\u0001\"","a":0.1,"01":null}"#
        );
        assert_eq!(
            value.to_json(true),
            r#"{"9":0,"10":null,"01":null,"a":0.1,"b":"\u0001\""}"#
        );
    }
}
