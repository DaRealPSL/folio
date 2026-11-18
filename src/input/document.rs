use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

/// Metadata from an optional front matter block at the top of a document.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct FrontMatter {
    pub title: Option<String>,
    pub description: Option<String>,
    /// Position in the sidebar; lower comes first.
    pub order: Option<i64>,
    /// Drafts are left out of documentation sites.
    pub draft: bool,
}

/// A Markdown source file.
#[derive(Debug, Clone)]
pub struct Document {
    /// Path on disk.
    pub source: PathBuf,
    /// Path relative to the docs root (the file name for single documents).
    pub rel: PathBuf,
    /// Markdown body with the front matter removed.
    pub content: String,
    pub meta: FrontMatter,
}

impl Document {
    pub fn load(source: &Path, rel: &Path) -> Result<Document> {
        let text = std::fs::read_to_string(source).map_err(|e| Error::io(source, e))?;
        let mut doc = Document::from_string(&text, rel);
        doc.source = source.to_path_buf();
        Ok(doc)
    }

    pub fn from_string(text: &str, rel: impl AsRef<Path>) -> Document {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let (meta, body) = split_front_matter(text);
        Document {
            source: rel.as_ref().to_path_buf(),
            rel: rel.as_ref().to_path_buf(),
            content: body.to_string(),
            meta,
        }
    }
}

/// Split a leading `---` … `---` block of `key: value` lines off a document.
///
/// Only a simple subset of YAML is understood. If the block contains anything
/// else, the text is assumed to be regular Markdown (a thematic break) and left alone.
pub fn split_front_matter(text: &str) -> (FrontMatter, &str) {
    let none = (FrontMatter::default(), text);
    let Some(rest) = text.strip_prefix("---") else { return none };
    let Some(rest) = rest.strip_prefix("\r\n").or_else(|| rest.strip_prefix('\n')) else { return none };

    let mut meta = FrontMatter::default();
    let mut offset = 0;
    for line in rest.split_inclusive('\n') {
        offset += line.len();
        let trimmed = line.trim();
        if trimmed == "---" || trimmed == "..." {
            return (meta, &rest[offset..]);
        }
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((key, value)) = trimmed.split_once(':') else { return none };
        if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
            return none;
        }
        let value = unquote(value.trim());
        match key {
            "title" => meta.title = Some(value.to_string()).filter(|v| !v.is_empty()),
            "description" => meta.description = Some(value.to_string()).filter(|v| !v.is_empty()),
            "order" | "weight" => meta.order = value.parse().ok(),
            "draft" => meta.draft = value == "true",
            _ => {}
        }
    }
    none
}

fn unquote(value: &str) -> &str {
    for quote in ['"', '\''] {
        if let Some(inner) = value.strip_prefix(quote).and_then(|v| v.strip_suffix(quote)) {
            return inner;
        }
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_front_matter() {
        let (meta, body) = split_front_matter("---\ntitle: \"Hello\"\norder: 2\ndraft: true\n---\n# Body\n");
        assert_eq!(meta.title.as_deref(), Some("Hello"));
        assert_eq!(meta.order, Some(2));
        assert!(meta.draft);
        assert_eq!(body, "# Body\n");
    }

    #[test]
    fn thematic_break_is_not_front_matter() {
        let text = "---\nJust a paragraph.\n\n---\n";
        let (meta, body) = split_front_matter(text);
        assert_eq!(meta, FrontMatter::default());
        assert_eq!(body, text);
    }

    #[test]
    fn unterminated_block_is_left_alone() {
        let text = "---\ntitle: x\n";
        assert_eq!(split_front_matter(text).1, text);
    }
}
