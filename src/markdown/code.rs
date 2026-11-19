//! Syntax highlighting for fenced code blocks.
//!
//! Tokens are emitted as CSS classes (`hl-keyword`, `hl-string`, …) rather than
//! inline colours, so every theme can style code with its own palette.

use std::sync::OnceLock;

use comrak::nodes::{NodeHtmlBlock, NodeValue};
use comrak::Node;
use syntect::html::{ClassStyle, ClassedHTMLGenerator};
use syntect::parsing::{SyntaxReference, SyntaxSet};
use syntect::util::LinesWithEndings;

use crate::diagnostics::Warning;
use crate::utils::escape_html;

const CLASS_STYLE: ClassStyle = ClassStyle::SpacedPrefixed { prefix: "hl-" };

/// Blocks larger than this are emitted without highlighting to keep builds fast.
const MAX_HIGHLIGHT_BYTES: usize = 512 * 1024;

fn syntaxes() -> &'static SyntaxSet {
    static SET: OnceLock<SyntaxSet> = OnceLock::new();
    SET.get_or_init(two_face::syntax::extra_newlines)
}

/// Load the syntax definitions up front (otherwise this happens on first use).
pub fn warm_up() {
    syntaxes();
}

/// Replace every code block in the tree with highlighted HTML, reporting
/// unclosed fences and languages that cannot be highlighted.
pub fn process<'a>(root: Node<'a>, warnings: &mut Vec<Warning>) {
    for node in root.descendants() {
        let mut ast = node.data.borrow_mut();
        let line = ast.sourcepos.start.line;
        if let NodeValue::CodeBlock(block) = &ast.value {
            if block.fenced && !block.closed {
                let fence = String::from(block.fence_char as char).repeat(block.fence_length);
                warnings.push(Warning::at(
                    line,
                    format!("code block opened with {fence} is never closed; it runs to the end of the document"),
                ));
            }
            if let Some(lang) = unsupported_language(&block.info) {
                warnings.push(Warning::at(
                    line,
                    format!("unknown code block language `{lang}`; rendered without highlighting"),
                ));
            }
            let literal = render_block(&block.literal, &block.info);
            ast.value = NodeValue::HtmlBlock(NodeHtmlBlock { block_type: 6, literal });
        }
    }
}

/// The language named in a fence info string, if Folio has no syntax for it.
fn unsupported_language(info: &str) -> Option<&str> {
    let lang = language_token(info);
    let plain = matches!(lang.to_ascii_lowercase().as_str(), "text" | "plain" | "plaintext" | "txt");
    (!lang.is_empty() && !plain && find_syntax(lang, "").is_none()).then_some(lang)
}

/// Render one code block: a language label, a copy button and the highlighted code.
pub fn render_block(code: &str, info: &str) -> String {
    let lang = language_token(info);
    let syntax = find_syntax(lang, code);
    let label = match (lang, syntax) {
        ("", Some(syntax)) => syntax.name.to_lowercase(),
        (lang, _) => lang.to_lowercase(),
    };
    let body = match syntax {
        Some(syntax) if code.len() <= MAX_HIGHLIGHT_BYTES => {
            highlight(code, syntax).unwrap_or_else(|| escape_html(code))
        }
        _ => escape_html(code),
    };

    let mut html = String::with_capacity(body.len() + 256);
    html.push_str("<div class=\"code-block\"><div class=\"code-tools\">");
    if !label.is_empty() {
        html.push_str("<span class=\"code-lang\">");
        html.push_str(&escape_html(&label));
        html.push_str("</span>");
    }
    html.push_str("<button class=\"code-copy\" type=\"button\" aria-label=\"Copy code\">Copy</button></div><pre><code");
    if !label.is_empty() {
        html.push_str(" class=\"language-");
        html.push_str(&escape_html(&label));
        html.push('"');
    }
    html.push('>');
    html.push_str(&body);
    html.push_str("</code></pre></div>\n");
    html
}

/// The language of a fence info string: ```` ```rust,ignore ```` → `rust`.
fn language_token(info: &str) -> &str {
    info.split(|c: char| c.is_whitespace() || c == ',' || c == '{').next().unwrap_or("")
}

fn find_syntax(lang: &str, code: &str) -> Option<&'static SyntaxReference> {
    let set = syntaxes();
    if lang.is_empty() {
        // No language given: detect from a shebang or similar first line.
        return set.find_syntax_by_first_line(code);
    }
    let lower = lang.to_ascii_lowercase();
    let token = match lower.as_str() {
        "shell" | "console" | "zsh" | "shellscript" => "bash",
        "jsonc" | "json5" => "json",
        "text" | "plain" | "plaintext" | "txt" => return None,
        other => other,
    };
    set.find_syntax_by_token(token)
}

fn highlight(code: &str, syntax: &SyntaxReference) -> Option<String> {
    let mut generator = ClassedHTMLGenerator::new_with_class_style(syntax, syntaxes(), CLASS_STYLE);
    for line in LinesWithEndings::from(code) {
        generator.parse_html_for_line_which_includes_newline(line).ok()?;
    }
    Some(generator.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highlights_known_languages() {
        let html = render_block("fn main() {}\n", "rust");
        assert!(html.contains("language-rust"));
        assert!(html.contains("hl-keyword") || html.contains("hl-storage"));
    }

    #[test]
    fn unknown_languages_are_escaped() {
        let html = render_block("<b>&</b>\n", "nosuchlang");
        assert!(html.contains("&lt;b&gt;&amp;&lt;/b&gt;"));
        assert!(html.contains("<span class=\"code-lang\">nosuchlang</span>"));
    }

    #[test]
    fn detects_language_from_first_line() {
        let html = render_block("#!/bin/bash\necho hi\n", "");
        assert!(html.contains("hl-"), "{html}");
    }

    #[test]
    fn reports_unsupported_languages() {
        assert_eq!(unsupported_language("nosuchlang"), Some("nosuchlang"));
        assert_eq!(unsupported_language("rust,ignore"), None);
        assert_eq!(unsupported_language("Shell"), None);
        assert_eq!(unsupported_language("text"), None);
        assert_eq!(unsupported_language(""), None);
    }

    #[test]
    fn info_string_extras_are_ignored() {
        assert_eq!(language_token("rust,ignore"), "rust");
        assert_eq!(language_token("js {1,3}"), "js");
        assert_eq!(language_token(""), "");
    }
}
