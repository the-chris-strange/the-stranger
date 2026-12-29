//! YAML documents.
//!
//! `yaml-edit` parses the text into a lossless syntax tree. Sorting reads that tree in two passes:
//! [`order`] decides where each collection's entries go, and [`render`] writes the text back out
//! with whole entries, and the comments that describe them, moved.

mod order;
mod render;
mod scalar;
mod wrap;

use std::str::FromStr;

use rowan::ast::AstNode;
use yaml_edit::validator::{Rule, Severity, Validator};
use yaml_edit::{Lang, SyntaxKind, YamlFile};

use crate::{Error, Sorter};

type SyntaxNode = rowan::SyntaxNode<Lang>;
type SyntaxToken = rowan::SyntaxToken<Lang>;

impl Sorter {
    /// Sort every document in a YAML stream, moving its text without reformatting it.
    ///
    /// Comments, tags, anchors and quoting stay as written, and so does line wrapping unless
    /// [`SortOptions::yaml_line_width`](crate::SortOptions::yaml_line_width) is set. An anchor stays before its aliases,
    /// which can take precedence over the requested order.
    ///
    /// # Errors
    ///
    /// Fails when the text is malformed, repeats a key or refers to an unknown anchor.
    pub fn yaml(&self, text: &str) -> Result<String, Error> {
        if text.replace("\r\n", "").contains('\r') {
            let message = "a carriage return is only supported before a line feed";
            return Err(Error::Parse(message.to_owned()));
        }
        let file = parse(text)?;
        let orders = order::orders(self, file.syntax())?;
        let sorted = render::render(file.syntax(), &orders);
        match self.yaml_line_width() {
            Some(width) => Ok(wrap::wrap(parse(&sorted)?.syntax(), width)),
            None => Ok(sorted),
        }
    }
}

fn parse(text: &str) -> Result<YamlFile, Error> {
    let file = YamlFile::from_str(text).map_err(|error| Error::Parse(error.to_string()))?;
    check(file.syntax(), text)?;
    Ok(file)
}

/// The line ending to write, going by the first line.
fn newline(source: &str) -> &'static str {
    match source.split_once('\n') {
        Some((line, _)) if line.ends_with('\r') => "\r\n",
        _ => "\n",
    }
}

/// Reject text that the parser accepts but YAML does not, before it is rearranged into nonsense.
fn check(root: &SyntaxNode, text: &str) -> Result<(), Error> {
    for violation in Validator::new().validate_syntax(root) {
        let is_flow = violation
            .text_range
            .is_some_and(|range| text[range.start as usize..].starts_with(['[', '{']));
        // Closing a flow collection without indentation is not strictly allowed, but common.
        let is_allowed = is_flow && violation.rule == Rule::InvalidIndentation;
        if violation.severity == Severity::Error && !is_allowed {
            let location = violation.location.unwrap_or_default();
            return Err(Error::Parse(format!("{} at {location}", violation.message)));
        }
    }
    Ok(())
}

/// A collection's entries, in written order.
fn entries(collection: &SyntaxNode) -> impl Iterator<Item = SyntaxNode> + use<> {
    collection.children().filter(|child| {
        matches!(
            child.kind(),
            SyntaxKind::MAPPING_ENTRY | SyntaxKind::SEQUENCE_ENTRY
        )
    })
}

fn is_collection(node: &SyntaxNode) -> bool {
    matches!(node.kind(), SyntaxKind::MAPPING | SyntaxKind::SEQUENCE)
}

/// Whether a collection is written with brackets or braces.
fn is_flow(collection: &SyntaxNode) -> bool {
    collection.children_with_tokens().any(|child| {
        matches!(
            child.kind(),
            SyntaxKind::LEFT_BRACE | SyntaxKind::LEFT_BRACKET
        )
    })
}
