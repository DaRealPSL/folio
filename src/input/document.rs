use std::path::{Path, PathBuf};

use crate::diagnostics::Warning;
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
    /// Lines of front matter above `content`, so body positions map back to the file.
    pub line_offset: usize,
    pub meta: FrontMatter,
    /// Problems found while reading the front matter.
    pub warnings: Vec<Warning>,
}

impl Document {
    pub fn load(source: &Path, rel: &Path) -> Result<Document> {
        let bytes = std::fs::read(source).map_err(|e| Error::io(source, e))?;
        let text = decode(source, bytes)?;
        let mut doc = Document::from_string(&text, rel);
        doc.source = source.to_path_buf();
        Ok(doc)
    }

    pub fn from_string(text: &str, rel: impl AsRef<Path>) -> Document {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let parsed = parse_front_matter(text);
        Document {
            source: rel.as_ref().to_path_buf(),
            rel: rel.as_ref().to_path_buf(),
            content: parsed.body.to_string(),
            line_offset: parsed.body_line - 1,
            meta: parsed.meta,
            warnings: parsed.warnings,
        }
    }
}

/// Read a file as UTF-8, explaining what went wrong when it is not.
fn decode(source: &Path, bytes: Vec<u8>) -> Result<String> {
    String::from_utf8(bytes).map_err(|err| {
        let bytes = err.as_bytes();
        let hint = if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
            "the file looks like UTF-16; re-save it as UTF-8"
        } else if bytes.iter().take(8192).any(|&b| b == 0) {
            "this looks like a binary file, not Markdown"
        } else {
            "Folio reads Markdown as UTF-8; re-save the file with UTF-8 encoding"
        };
        Error::InvalidEncoding {
            path: source.to_path_buf(),
            offset: err.utf8_error().valid_up_to(),
            hint,
        }
    })
}

/// The outcome of looking for front matter at the top of a document.
#[derive(Debug)]
pub struct ParsedFrontMatter<'a> {
    pub meta: FrontMatter,
    pub body: &'a str,
    /// 1-based line of the file on which `body` starts.
    pub body_line: usize,
    pub warnings: Vec<Warning>,
}

/// Split a leading `---` … `---` block of `key: value` lines off a document.
///
/// Only a simple subset of YAML is understood. If the block contains anything
/// else, the text is assumed to be regular Markdown (a thematic break) and left alone.
pub fn split_front_matter(text: &str) -> (FrontMatter, &str) {
    let parsed = parse_front_matter(text);
    (parsed.meta, parsed.body)
}

/// Like [`split_front_matter`], but also reports where the body starts and
/// what looked wrong with a block that was probably meant as front matter.
pub fn parse_front_matter(text: &str) -> ParsedFrontMatter<'_> {
    let none = |warnings| ParsedFrontMatter { meta: FrontMatter::default(), body: text, body_line: 1, warnings };
    let Some(rest) = text.strip_prefix("---") else { return none(Vec::new()) };
    let Some(rest) = rest.strip_prefix("\r\n").or_else(|| rest.strip_prefix('\n')) else { return none(Vec::new()) };

    let mut meta = FrontMatter::default();
    let mut warnings = Vec::new();
    // Once a `key: value` line is seen, the block was meant as front matter,
    // so problems with it are worth reporting rather than silently ignored.
    let mut has_keys = false;
    let mut offset = 0;
    for (index, line) in rest.split_inclusive('\n').enumerate() {
        let line_no = index + 2;
        offset += line.len();
        let trimmed = line.trim();
        if trimmed == "---" || trimmed == "..." {
            return ParsedFrontMatter { meta, body: &rest[offset..], body_line: line_no + 1, warnings };
        }
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let key_value = trimmed
            .split_once(':')
            .filter(|(key, _)| !key.is_empty() && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'));
        let Some((key, value)) = key_value else {
            if !has_keys {
                return none(Vec::new());
            }
            return none(vec![Warning::at(
                line_no,
                format!(
                    "front matter line `{trimmed}` is not a `key: value` pair; \
                     the whole block was ignored and rendered as Markdown"
                ),
            )]);
        };
        has_keys = true;
        let value = unquote(value.trim());
        match key {
            "title" => meta.title = Some(value.to_string()).filter(|v| !v.is_empty()),
            "description" => meta.description = Some(value.to_string()).filter(|v| !v.is_empty()),
            "order" | "weight" => {
                meta.order = value.parse().ok();
                if meta.order.is_none() {
                    warnings.push(Warning::at(line_no, format!("`{key}` must be a whole number, got `{value}`; ignored")));
                }
            }
            "draft" => {
                meta.draft = value == "true";
                if value != "true" && value != "false" {
                    warnings.push(Warning::at(
                        line_no,
                        format!("`draft` must be `true` or `false`, got `{value}`; treated as `false`"),
                    ));
                }
            }
            _ => {}
        }
    }
    if !has_keys {
        return none(Vec::new());
    }
    none(vec![Warning::at(1, "front matter is never closed with `---`; it was rendered as Markdown")])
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
        let parsed = parse_front_matter(text);
        assert_eq!(parsed.body, text);
        assert_eq!(parsed.warnings.len(), 1);
        assert_eq!(parsed.warnings[0].line, Some(1));
        assert!(parsed.warnings[0].message.contains("never closed"));
    }

    #[test]
    fn thematic_break_does_not_warn() {
        assert!(parse_front_matter("---\nJust a paragraph.\n\n---\n").warnings.is_empty());
        assert!(parse_front_matter("---\n\nText\n").warnings.is_empty());
    }

    #[test]
    fn body_line_counts_front_matter() {
        let parsed = parse_front_matter("---\ntitle: x\n---\n# Body\n");
        assert_eq!(parsed.body_line, 4);
        assert_eq!(parse_front_matter("# Body\n").body_line, 1);
    }

    #[test]
    fn invalid_values_warn() {
        let parsed = parse_front_matter("---\ntitle: x\norder: first\ndraft: yes\n---\n");
        assert_eq!(parsed.meta.order, None);
        assert!(!parsed.meta.draft);
        let lines: Vec<_> = parsed.warnings.iter().map(|w| w.line).collect();
        assert_eq!(lines, [Some(3), Some(4)]);
        assert!(parsed.warnings[0].message.contains("`order`"));
        assert!(parsed.warnings[1].message.contains("`draft`"));
    }

    #[test]
    fn malformed_line_in_front_matter_warns() {
        let text = "---\ntitle: x\nnot a pair\n---\n";
        let parsed = parse_front_matter(text);
        assert_eq!(parsed.body, text);
        assert_eq!(parsed.meta, FrontMatter::default());
        assert_eq!(parsed.warnings[0].line, Some(3));
    }

    #[test]
    fn invalid_utf8_is_explained() {
        let err = decode(Path::new("a.md"), vec![b'#', b' ', 0xC3, 0x28]).unwrap_err();
        assert!(err.to_string().contains("not valid UTF-8 (invalid byte at offset 2)"), "{err}");
        let err = decode(Path::new("a.md"), vec![0xFF, 0xFE, b'#', 0]).unwrap_err();
        assert!(err.to_string().contains("UTF-16"), "{err}");
    }
}
