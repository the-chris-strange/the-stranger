//! Reading scalars as the YAML 1.2 core schema does.

use rowan::ast::AstNode;
use yaml_edit::Scalar;

use super::SyntaxNode;
use crate::value::Value;

/// The value of a scalar, given any tag on it.
pub(super) fn value(node: &SyntaxNode, tag: Option<&str>) -> Value {
    let text = Scalar::cast(node.clone()).map_or_else(String::new, |scalar| scalar.as_string());
    let is_plain = !node.text().to_string().starts_with(['"', '\'', '|', '>']);
    let resolves = match tag {
        None => is_plain,
        Some(tag) => matches!(tag, "!!bool" | "!!float" | "!!int" | "!!null"),
    };
    if resolves {
        plain(text)
    } else {
        Value::String(text)
    }
}

fn plain(text: String) -> Value {
    match text.as_str() {
        "" | "~" | "null" | "Null" | "NULL" => Value::Null,
        "true" | "True" | "TRUE" => Value::Bool(true),
        "false" | "False" | "FALSE" => Value::Bool(false),
        ".nan" | ".NaN" | ".NAN" => Value::Number(f64::NAN),
        _ => number(&text).map_or(Value::String(text), Value::Number),
    }
}

fn number(text: &str) -> Option<f64> {
    for (prefix, radix) in [("0o", 8), ("0x", 16)] {
        if let Some(digits) = text.strip_prefix(prefix) {
            let mut total = 0.0;
            for digit in digits.chars() {
                total = total * f64::from(radix) + f64::from(digit.to_digit(radix)?);
            }
            return (!digits.is_empty()).then_some(total);
        }
    }
    let (sign, digits) = match text.strip_prefix('-') {
        Some(digits) => (-1.0, digits),
        None => (1.0, text.strip_prefix('+').unwrap_or(text)),
    };
    if matches!(digits, ".inf" | ".Inf" | ".INF") {
        return Some(sign * f64::INFINITY);
    }
    // Rust also reads words such as `inf` and `nan`, which YAML does not.
    let looks_numeric = digits.starts_with(|c: char| c.is_ascii_digit() || c == '.')
        && digits
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '+' | '-'));
    if !looks_numeric {
        return None;
    }
    digits.parse::<f64>().ok().map(|number| sign * number)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_plain_scalars() {
        for (text, expected) in [
            ("012", 12.0),
            ("0o14", 12.0),
            ("0xfF", 255.0),
            ("-1.5e3", -1500.0),
            ("+.5", 0.5),
            ("5.", 5.0),
            ("-.INF", f64::NEG_INFINITY),
        ] {
            assert_eq!(plain(text.into()), Value::Number(expected), "{text}");
        }
        for text in [
            "yes",
            "1_000",
            "0x",
            "0o8",
            "1e",
            ".",
            "-",
            "inf",
            "nan",
            "--1",
            "2024-01-01",
        ] {
            assert_eq!(plain(text.into()), Value::String(text.into()), "{text}");
        }
        assert_eq!(plain("~".into()), Value::Null);
        assert_eq!(plain("True".into()), Value::Bool(true));
    }
}
