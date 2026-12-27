//! YAML frontmatter at the start of Markdown documents.

use crate::{Error, Sorter};

impl Sorter {
    /// Sort the YAML between a document's opening `---` lines, leaving the body unchanged.
    ///
    /// A document without complete frontmatter is returned as it is.
    ///
    /// # Errors
    ///
    /// Fails when the frontmatter is not valid YAML.
    pub fn frontmatter(&self, text: &str) -> Result<String, Error> {
        let Some((start, end)) = find(text) else {
            return Ok(text.to_owned());
        };
        let sorted = self.yaml(&text[start..end])?;
        Ok([&text[..start], &sorted, &text[end..]].concat())
    }

    /// Sort frontmatter like [`Sorter::frontmatter`], but return `None` when it is not valid YAML.
    ///
    /// A document without frontmatter is not invalid, and is returned as it is.
    pub fn try_frontmatter(&self, text: &str) -> Option<String> {
        self.frontmatter(text).ok()
    }
}

/// The byte range between the fences, including the line break before the closing one.
fn find(text: &str) -> Option<(usize, usize)> {
    let rest = text.strip_prefix("---")?;
    let rest = rest
        .strip_prefix("\r\n")
        .or_else(|| rest.strip_prefix('\n'))?;
    let start = text.len() - rest.len();
    let mut line_start = start;
    for line in rest.split_inclusive('\n') {
        let content = line.strip_suffix('\n').unwrap_or(line);
        if content.strip_suffix('\r').unwrap_or(content) == "---" {
            return Some((start, line_start));
        }
        line_start += line.len();
    }
    None
}
