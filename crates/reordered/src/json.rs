//! JSON, JSONC and JSON5 documents.

use std::collections::HashMap;

use jsonc_parser::ParseOptions;
use jsonc_parser::cst::{
    CstArray, CstContainerNode, CstNode, CstObject, CstObjectProp, CstRootNode,
};

use crate::path::PathSegment;
use crate::value::Value;
use crate::{Error, Sorter};

const SYNTAX: ParseOptions = ParseOptions {
    allow_comments: true,
    allow_loose_object_property_names: true,
    allow_trailing_commas: true,
    allow_missing_commas: false,
    allow_single_quoted_strings: true,
    allow_hexadecimal_numbers: true,
    allow_unary_plus_numbers: true,
    allow_bare_decimal_point_numbers: true,
    allow_non_finite_numbers: true,
    allow_extended_string_escapes: true,
};

impl Sorter {
    /// Sort a JSON document, moving its text without reformatting it.
    ///
    /// Numbers, string escapes and duplicate keys stay as written.
    ///
    /// # Errors
    ///
    /// Fails when the text is not standard JSON.
    pub fn json(&self, text: &str) -> Result<String, Error> {
        check_json(text)?;
        self.jsonc(text)
    }

    /// Sort JSON with comments, also accepting trailing commas and JSON5 syntax.
    ///
    /// Comments move with the property or value they were written beside or above.
    ///
    /// # Errors
    ///
    /// Fails when the text is malformed.
    pub fn jsonc(&self, text: &str) -> Result<String, Error> {
        let (root, value) = parse(text)?;
        self.sort_node(&value, &mut Vec::new());
        Ok(root.to_string())
    }

    fn sort_node(&self, node: &CstNode, path: &mut Vec<PathSegment>) {
        if let Some(object) = node.as_object() {
            self.sort_object(&object, path);
        } else if let Some(array) = node.as_array() {
            self.sort_array(&array, path);
        }
    }

    fn sort_object(&self, object: &CstObject, path: &mut Vec<PathSegment>) {
        let properties = object.properties();
        let keys: Vec<String> = properties.iter().map(property_name).collect();
        for (property, key) in properties.iter().zip(&keys) {
            if let Some(value) = property.value() {
                path.push(PathSegment::Key(key.clone()));
                self.sort_node(&value, path);
                path.pop();
            }
        }
        if let Some(order) = self.object_order(path, &keys) {
            move_properties(object, &properties, &order);
        }
    }

    fn sort_array(&self, array: &CstArray, path: &mut Vec<PathSegment>) {
        let elements = array.elements();
        for (index, element) in elements.iter().enumerate() {
            path.push(PathSegment::Index(index));
            self.sort_node(element, path);
            path.pop();
        }
        let values = || elements.iter().map(value_of).collect();
        if let Some(order) = self.array_order(path, elements.len(), values) {
            sort_array_by(array, &order);
        }
    }
}

/// Reject text that is not standard JSON.
///
/// The syntax tree's parser accepts comments and raw line breaks in strings at any setting.
pub(crate) fn check_json(text: &str) -> Result<(), Error> {
    serde_json::from_str::<serde::de::IgnoredAny>(text)
        .map(|_| ())
        .map_err(|error| Error::Parse(error.to_string()))
}

/// Parse text into a syntax tree and its top-level value.
pub(crate) fn parse(text: &str) -> Result<(CstRootNode, CstNode), Error> {
    let root =
        CstRootNode::parse(text, &SYNTAX).map_err(|error| Error::Parse(error.to_string()))?;
    let value = root
        .value()
        .ok_or_else(|| Error::Parse("the document is empty".to_owned()))?;
    Ok((root, value))
}

/// Reorder an object, given a function from its keys to the order of their positions.
#[cfg(feature = "package-json")]
pub(crate) fn sort_object_by(object: &CstObject, order: impl FnOnce(&[String]) -> Vec<usize>) {
    let properties = object.properties();
    let keys: Vec<String> = properties.iter().map(property_name).collect();
    move_properties(object, &properties, &order(&keys));
}

fn move_properties(object: &CstObject, properties: &[CstObjectProp], order: &[usize]) {
    let ranks = ranks(order, |index| properties[index].child_index());
    object
        .sort_properties()
        .by_key(|property| ranks[&property.child_index()]);
}

/// Reorder an array, given the order of its elements' positions.
pub(crate) fn sort_array_by(array: &CstArray, order: &[usize]) {
    let elements = array.elements();
    let ranks = ranks(order, |index| elements[index].child_index());
    array
        .sort_elements()
        .by_key(|element| ranks[&element.child_index()]);
}

/// New positions, looked up by where each node sits among its parent's children.
fn ranks(order: &[usize], child_index: impl Fn(usize) -> usize) -> HashMap<usize, usize> {
    let ranked = order.iter().enumerate();
    ranked
        .map(|(rank, &index)| (child_index(index), rank))
        .collect()
}

/// Parsing has already rejected names and strings that cannot be decoded.
pub(crate) fn property_name(property: &CstObjectProp) -> String {
    property.decoded_name().unwrap_or_default()
}

pub(crate) fn value_of(node: &CstNode) -> Value {
    if let CstNode::Container(container) = node {
        return match container {
            CstContainerNode::Array(array) => {
                Value::Array(array.elements().iter().map(value_of).collect())
            }
            CstContainerNode::Object(object) => {
                let properties = object.properties();
                let entries = properties.iter().map(|property| {
                    let value = property.value().as_ref().map_or(Value::Null, value_of);
                    (property_name(property), value)
                });
                Value::Object(entries.collect())
            }
            CstContainerNode::ObjectProp(_) | CstContainerNode::Root(_) => Value::Null,
        };
    }
    if let Some(string) = node.as_string_lit() {
        Value::String(string.decoded_value().unwrap_or_default())
    } else if let Some(number) = node.as_number_lit() {
        Value::Number(parse_number(&number.to_string()))
    } else if let Some(boolean) = node.as_boolean_lit() {
        Value::Bool(boolean.value())
    } else {
        Value::Null
    }
}

/// Read a JSON5 number as JavaScript does, to the nearest double.
fn parse_number(text: &str) -> f64 {
    let (sign, digits) = match text.strip_prefix('-') {
        Some(digits) => (-1.0, digits),
        None => (1.0, text.strip_prefix('+').unwrap_or(text)),
    };
    let hexadecimal = digits
        .strip_prefix("0x")
        .or_else(|| digits.strip_prefix("0X"));
    let magnitude = match hexadecimal {
        Some(hex) => match u128::from_str_radix(hex, 16) {
            Ok(value) => value as f64,
            // Beyond 128 bits, accumulate digits; the exact rounding does not affect sorting.
            Err(_) => hex
                .chars()
                .filter_map(|c| c.to_digit(16))
                .fold(0.0, |total, digit| total * 16.0 + f64::from(digit)),
        },
        None => digits.parse().unwrap_or(f64::NAN),
    };
    sign * magnitude
}
