//! Writing a syntax tree back out with its entries reordered.
//!
//! In a block collection, a comment moves with the entry below it, or with the entry above it when
//! it is indented further than the entries. Blank lines between entries keep their positions.

use std::cell::Cell;

use yaml_edit::SyntaxKind;

use super::order::Orders;
use super::{SyntaxNode, SyntaxToken, entries, is_flow};

pub(super) fn render(root: &SyntaxNode, orders: &Orders) -> String {
    let source = root.text().to_string();
    if orders.is_empty() {
        return source;
    }
    let newline = match source.split_once('\n') {
        Some((line, _)) if line.ends_with('\r') => "\r\n",
        _ => "\n",
    };
    let renderer = Renderer {
        newline,
        orders,
        source: &source,
        written: Cell::new(0),
    };
    let mut out = Out::default();
    renderer.node(root, &mut out);
    out.text
}

struct Renderer<'a> {
    newline: &'static str,
    orders: &'a Orders,
    source: &'a str,
    /// Where the source text written ahead of its place in the tree ends.
    written: Cell<usize>,
}

impl Renderer<'_> {
    fn node(&self, node: &SyntaxNode, out: &mut Out) {
        if let Some(order) = self.orders.get(node) {
            if is_flow(node) {
                self.flow(node, order, out);
            } else {
                self.block(node, order, out);
            }
            return;
        }
        for child in node.children_with_tokens() {
            match child {
                rowan::NodeOrToken::Node(child) => self.node(&child, out),
                rowan::NodeOrToken::Token(token) if start(&token) >= self.written.get() => {
                    out.push(Some(start(&token)), token.text());
                }
                rowan::NodeOrToken::Token(_) => {}
            }
        }
        if node.kind() == SyntaxKind::SCALAR {
            out.scalar = self.block_scalar(node);
        }
    }

    fn block_scalar(&self, node: &SyntaxNode) -> Option<BlockScalar> {
        let text = node.text().to_string();
        if !text.starts_with(['|', '>']) {
            return None;
        }
        let header = text.split(['\n', '#']).next().unwrap_or_default();
        let line = self.line_before(node.text_range().start().into());
        Some(BlockScalar {
            end: node.text_range().end().into(),
            indent: line.len() - line.trim_start_matches(' ').len(),
            keeps_blank_lines: header.contains('+'),
        })
    }

    /// The text between the start of a line and an offset within it.
    fn line_before(&self, offset: usize) -> &str {
        let before = &self.source[..offset];
        let line = before.rfind('\n').map_or(0, |newline| newline + 1);
        before[line..].trim_start_matches('\u{feff}')
    }

    fn block(&self, node: &SyntaxNode, order: &[usize], out: &mut Out) {
        let ranges = ranges(node);
        // The first entry can share a line with its parent, but the second cannot.
        let column = self.line_before(ranges[1].0).chars().count();
        let indent = " ".repeat(column);

        let node_start = node.text_range().start().into();
        let node_end: usize = node.text_range().end().into();
        out.push(Some(node_start), &self.source[node_start..ranges[0].0]);
        let (first_lead, is_mid_line) = out.take_lead(column);

        let mut lead = first_lead;
        let mut leads = Vec::with_capacity(ranges.len());
        let mut bodies = Vec::with_capacity(ranges.len());
        // The blank lines after each entry, and for the last entry everything after it.
        let mut gaps = Vec::with_capacity(ranges.len());
        let mut has_final_newline = true;
        for (index, entry) in entries(node).enumerate() {
            let mut body = Out::default();
            self.node(&entry, &mut body);
            let end = ranges[index].1.max(self.written.get());
            let next = ranges.get(index + 1);
            let after = &self.source[end..next.map_or(node_end.max(end), |next| next.0)];
            // Comments after the last entry can lie outside this collection.
            let candidates = next.map_or(&self.source[end..], |_| after);
            let is_mid_line = !self.source[..end].ends_with('\n');
            let attached = attached_len(candidates, is_mid_line, column);
            body.push(Some(end), &candidates[..attached]);
            self.written.set(end + attached);
            let mut gap = body.take_blank_lines();
            let rest = after.get(attached..).unwrap_or_default();
            leads.push(std::mem::take(&mut lead));
            if next.is_some() {
                let blank = blank_len(rest);
                gap.push_str(&rest[..blank]);
                rest[blank..].trim_end_matches(' ').clone_into(&mut lead);
            } else {
                has_final_newline = body.text.ends_with('\n');
                gap.push_str(rest);
            }
            bodies.push(body);
            gaps.push(gap);
        }

        for (slot, &index) in order.iter().enumerate() {
            if slot > 0 {
                out.push(None, &gaps[slot - 1]);
            }
            let lead = &leads[index];
            if slot > 0 || !is_mid_line {
                out.push(None, lead);
                out.push(None, &indent);
            } else if !lead.is_empty() {
                out.push(None, lead.trim_start());
                out.push(None, &indent);
            }
            let mut body = std::mem::take(&mut bodies[index]);
            let is_last = slot + 1 == order.len();
            if !body.text.ends_with('\n') && !is_last {
                body.finish_line(self.newline);
            } else if is_last && !has_final_newline && body.scalar.is_none() {
                let trimmed = body.text.trim_end_matches(['\r', '\n']).len();
                body.text.truncate(trimmed);
            }
            out.append(body);
        }
        out.push(None, &gaps[order.len() - 1]);
    }

    fn flow(&self, node: &SyntaxNode, order: &[usize], out: &mut Out) {
        let node_start: usize = node.text_range().start().into();
        let node_end: usize = node.text_range().end().into();
        let close = node_end - 1;
        let mut contents = Vec::with_capacity(order.len());
        let mut bodies = Vec::with_capacity(order.len());
        for entry in entries(node) {
            let entry_end: usize = entry.text_range().end().into();
            let end = content_end(&entry);
            let mut body = Out::default();
            self.node(&entry, &mut body);
            // Only separators and comments follow the content, and they are written unchanged.
            body.text.truncate(body.text.len() - (entry_end - end));
            contents.push((entry.text_range().start().into(), end));
            bodies.push(body.text);
        }
        // What lies before the first entry, between entries and after the last one.
        let mut between = Vec::with_capacity(order.len() + 1);
        let mut previous = node_start + 1;
        for &(start, end) in &contents {
            between.push(&self.source[previous..start]);
            previous = end;
        }
        between.push(&self.source[previous..close]);

        let bracket = &self.source[node_start..=node_start];
        if !between.iter().any(|text| text.contains('#')) {
            out.push(None, bracket);
            for (&index, before) in order.iter().zip(&between) {
                out.push(None, before);
                out.push(None, &bodies[index]);
            }
            out.push(None, between[order.len()]);
            out.push(None, &self.source[close..node_end]);
            return;
        }

        // A comment runs to the end of its line, so comments can only move on lines of their own.
        let own_line = |offset| {
            let line = self.line_before(offset);
            line.trim().is_empty().then(|| line.to_owned())
        };
        let close_indent = own_line(close);
        let indent = contents
            .iter()
            .find_map(|&(start, _)| own_line(start))
            .unwrap_or_else(|| format!("{}  ", close_indent.as_deref().unwrap_or_default()));
        let close_indent = close_indent.unwrap_or_else(|| indent.clone());
        let comments: Vec<Comments> = between.iter().map(|text| Comments::read(text)).collect();
        let has_final_comma = between[order.len()].lines().any(|line| {
            line.split('#')
                .next()
                .is_some_and(|code| code.contains(','))
        });

        let mut text = bracket.to_owned();
        let end_line = |text: &mut String, comment: Option<&str>| {
            if let Some(comment) = comment {
                text.push(' ');
                text.push_str(comment);
            }
            text.push_str(self.newline);
        };
        let own_lines = |text: &mut String, comments: &Comments| {
            for comment in &comments.own_lines {
                text.push_str(&indent);
                text.push_str(comment);
                text.push_str(self.newline);
            }
        };
        end_line(&mut text, comments[0].same_line);
        for (slot, &index) in order.iter().enumerate() {
            own_lines(&mut text, &comments[index]);
            text.push_str(&indent);
            text.push_str(&bodies[index]);
            if slot + 1 < order.len() || has_final_comma {
                text.push(',');
            }
            end_line(&mut text, comments[index + 1].same_line);
        }
        own_lines(&mut text, &comments[order.len()]);
        text.push_str(&close_indent);
        text.push_str(&self.source[close..node_end]);
        out.push(None, &text);
    }
}

/// The comments between two entries of a flow collection.
struct Comments<'a> {
    own_lines: Vec<&'a str>,
    same_line: Option<&'a str>,
}

impl<'a> Comments<'a> {
    fn read(text: &'a str) -> Self {
        let comment = |line: &'a str| line.find('#').map(|hash| line[hash..].trim_end());
        let mut lines = text.lines();
        Self {
            same_line: lines.next().and_then(comment),
            own_lines: lines.filter_map(comment).collect(),
        }
    }
}

fn start(token: &SyntaxToken) -> usize {
    token.text_range().start().into()
}

fn ranges(collection: &SyntaxNode) -> Vec<(usize, usize)> {
    entries(collection)
        .map(|entry| {
            let range = entry.text_range();
            (range.start().into(), range.end().into())
        })
        .collect()
}

/// Where a flow entry's content ends, before any comma, comments and spacing.
fn content_end(entry: &SyntaxNode) -> usize {
    let mut token = entry.last_token();
    while let Some(current) = token {
        let range = current.text_range();
        if range.start() < entry.text_range().start() {
            break;
        }
        if !range.is_empty()
            && !matches!(
                current.kind(),
                SyntaxKind::COMMA
                    | SyntaxKind::COMMENT
                    | SyntaxKind::INDENT
                    | SyntaxKind::NEWLINE
                    | SyntaxKind::WHITESPACE
            )
        {
            return range.end().into();
        }
        token = current.prev_token();
    }
    entry.text_range().start().into()
}

/// How much of the text after an entry belongs to it: the rest of its line, and any comments
/// indented further than the entries.
fn attached_len(after: &str, is_mid_line: bool, column: usize) -> usize {
    let mut attached = 0;
    let mut position = 0;
    for (index, line) in after.split_inclusive('\n').enumerate() {
        position += line.len();
        let content = line.trim_start_matches(' ');
        if index == 0 && is_mid_line
            || content.starts_with('#') && line.len() - content.len() > column
        {
            attached = position;
        } else if !content.trim().is_empty() {
            break;
        }
    }
    attached
}

/// The length of the blank lines a text starts with, not counting an unfinished line.
fn blank_len(text: &str) -> usize {
    text.split_inclusive('\n')
        .take_while(|line| line.ends_with('\n') && line.trim().is_empty())
        .map(str::len)
        .sum()
}

/// A literal or folded scalar, whose content can absorb the lines written after it.
struct BlockScalar {
    /// Where it ended in the source.
    end: usize,
    /// The indentation of the line it starts on, which its content must exceed.
    indent: usize,
    keeps_blank_lines: bool,
}

/// Text being written.
#[derive(Default)]
struct Out {
    /// Spacing after `scalar` that are not yet known to be safe to write.
    held: String,
    /// The block scalar that the text so far ends with.
    scalar: Option<BlockScalar>,
    text: String,
}

impl Out {
    /// Add source text, given its offset if it might follow what it followed in the source.
    fn push(&mut self, offset: Option<usize>, text: &str) {
        if text.is_empty() {
            return;
        }
        let Some(scalar) = &self.scalar else {
            self.text.push_str(text);
            return;
        };
        if offset == Some(scalar.end) && self.held.is_empty() {
            self.scalar = None;
            self.text.push_str(text);
            return;
        }
        let mut rest = text;
        while let Some(next) = rest.chars().next() {
            match next {
                ' ' | '\t' => self.held.push(next),
                '\r' if rest.starts_with("\r\n") => {}
                '\n' => {
                    self.held.clear();
                    if !scalar.keeps_blank_lines {
                        let consumed = &text[..text.len() - rest.len()];
                        let newline = if consumed.ends_with('\r') {
                            "\r\n"
                        } else {
                            "\n"
                        };
                        self.text.push_str(newline);
                    }
                }
                _ => {
                    if next == '#' {
                        // A tab here would count as content rather than indentation.
                        let spaces = self.held.find('\t').unwrap_or(self.held.len());
                        self.held.truncate(spaces.min(scalar.indent));
                    }
                    self.settle();
                    self.text.push_str(rest);
                    return;
                }
            }
            rest = &rest[next.len_utf8()..];
        }
    }

    /// Add text that starts with an entry's content.
    fn append(&mut self, other: Self) {
        self.settle();
        self.text.push_str(&other.text);
        self.scalar = other.scalar;
    }

    fn finish_line(&mut self, newline: &str) {
        let line = self.text.rfind('\n').map_or(0, |newline| newline + 1);
        if self.text[line..].trim().is_empty() {
            // Ending this line would add a blank one to a scalar that keeps them.
            self.text.truncate(line);
        } else {
            self.text.push_str(newline);
        }
    }

    fn settle(&mut self) {
        self.text.push_str(&self.held);
        self.held.clear();
        self.scalar = None;
    }

    /// Remove the comments directly above the entry about to be written, and its indentation.
    ///
    /// Also tells whether the entry starts partway through a line, where it has no such comments.
    fn take_lead(&mut self, column: usize) -> (String, bool) {
        self.settle();
        let line = self.text.rfind('\n').map_or(0, |newline| newline + 1);
        if !self.text[line..].trim_matches(' ').is_empty() {
            return (String::new(), true);
        }
        self.text.truncate(line);
        let mut lead = line;
        let mut position = line;
        for line in self.text.split_inclusive('\n').rev() {
            let content = line.trim_start_matches(' ');
            // Editors only read this comment at the top of a file.
            if !content.starts_with('#') || content.contains("yaml-language-server:") {
                break;
            }
            position -= line.len();
            if line.len() - content.len() <= column {
                lead = position;
            }
        }
        (self.text.split_off(lead), false)
    }

    /// Remove blank lines from the end, unless they are part of a scalar's value.
    fn take_blank_lines(&mut self) -> String {
        self.held.clear();
        if self
            .scalar
            .as_ref()
            .is_some_and(|scalar| scalar.keeps_blank_lines)
        {
            return String::new();
        }
        let blank: usize = self
            .text
            .split_inclusive('\n')
            .rev()
            .take_while(|line| line.trim().is_empty())
            .map(str::len)
            .sum();
        self.text.split_off(self.text.len() - blank)
    }
}
