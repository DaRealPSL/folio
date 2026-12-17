//! Safe mode: rendering Markdown whose authors are not trusted.
//!
//! By default Folio passes raw HTML through and keeps every link target, so a
//! Markdown author can run scripts in the generated site. In safe mode the
//! parsed document is cleaned before Folio adds its own markup:
//!
//! - Raw HTML is kept only when every tag in it is a plain, attribute-free tag
//!   from [`ALLOWED_TAGS`] (or an HTML comment). Anything else — scripts, event
//!   handlers, `style`, `<iframe>`, an attribute of any kind — is shown as text.
//! - Link and image targets must use an allowed scheme or be relative, so
//!   `javascript:`, `vbscript:`, `data:` documents and `file:` URLs are dropped.
//!
//! Folio's own markup (heading anchors, highlighted code, callouts) is added
//! after this pass and is not affected.

use std::borrow::Cow;

use comrak::nodes::{NodeCodeBlock, NodeValue};
use comrak::Node;

use crate::diagnostics::Warning;

/// Tags an author may use in safe mode, without attributes.
pub const ALLOWED_TAGS: &[&str] = &[
    "abbr", "b", "bdi", "bdo", "blockquote", "br", "caption", "cite", "code", "dd", "del", "details", "dfn", "div",
    "dl", "dt", "em", "figcaption", "figure", "h1", "h2", "h3", "h4", "h5", "h6", "hr", "i", "ins", "kbd", "li", "mark",
    "ol", "p", "pre", "q", "rp", "rt", "ruby", "s", "samp", "small", "span", "strong", "sub", "summary", "sup", "table",
    "tbody", "td", "tfoot", "th", "thead", "time", "tr", "u", "ul", "var", "wbr",
];

/// URL schemes links may use in safe mode. Relative URLs are always allowed.
const LINK_SCHEMES: &[&str] = &["http", "https", "mailto", "tel"];
/// URL schemes images may use in safe mode. `data:image/…` is allowed separately.
const IMAGE_SCHEMES: &[&str] = &["http", "https"];

/// Show raw HTML that is not plainly harmless as text. Run this before Folio
/// adds its own HTML nodes.
pub fn sanitize_html<'a>(root: Node<'a>, warnings: &mut Vec<Warning>) {
    for node in root.descendants() {
        let mut ast = node.data.borrow_mut();
        let line = ast.sourcepos.start.line;
        match &mut ast.value {
            NodeValue::HtmlInline(html) => {
                if let Err(tag) = check_html(html) {
                    warnings.push(blocked_html(line, &tag));
                    let text = std::mem::take(html);
                    ast.value = NodeValue::Text(Cow::Owned(text));
                }
            }
            NodeValue::HtmlBlock(block) => {
                if let Err(tag) = check_html(&block.literal) {
                    warnings.push(blocked_html(line, &tag));
                    // Show the markup as an HTML code block, so the author sees what was kept out.
                    let literal = std::mem::take(&mut block.literal);
                    ast.value = NodeValue::CodeBlock(Box::new(NodeCodeBlock {
                        fenced: true,
                        fence_char: b'`',
                        fence_length: 3,
                        fence_offset: 0,
                        info: "html".to_string(),
                        literal,
                        closed: true,
                    }));
                }
            }
            _ => {}
        }
    }
}

/// Remove link and image targets with a disallowed scheme. Run this after
/// Folio rewrites URLs, which only ever produces relative routes and
/// `data:image/` URIs.
pub fn sanitize_urls<'a>(root: Node<'a>, warnings: &mut Vec<Warning>) {
    for node in root.descendants() {
        let mut ast = node.data.borrow_mut();
        let line = ast.sourcepos.start.line;
        let (kind, url) = match &mut ast.value {
            NodeValue::Link(link) if !url_allowed(&link.url, LINK_SCHEMES, false) => ("link", &mut link.url),
            NodeValue::Image(image) if !url_allowed(&image.url, IMAGE_SCHEMES, true) => ("image", &mut image.url),
            _ => continue,
        };
        warnings.push(blocked_url(line, kind, url));
        url.clear();
    }
}

fn blocked_html(line: usize, tag: &str) -> Warning {
    Warning::at(
        line,
        format!("raw HTML `{tag}` is not allowed in safe mode and is shown as text (only attribute-free tags such as <kbd> or <details> are kept)"),
    )
}

fn blocked_url(line: usize, kind: &str, url: &str) -> Warning {
    let shown: String = url.chars().take(60).collect();
    let ellipsis = if url.chars().count() > 60 { "…" } else { "" };
    Warning::at(line, format!("{kind} target `{shown}{ellipsis}` uses a scheme that is not allowed in safe mode and was removed"))
}

/// `Ok` when every tag in `html` is allowed; otherwise the first offending tag.
pub fn check_html(html: &str) -> Result<(), String> {
    let mut rest = html;
    while let Some(start) = rest.find('<') {
        rest = &rest[start..];
        if let Some(comment) = rest.strip_prefix("<!--") {
            let end = comment.find("-->").ok_or_else(|| "<!--".to_string())?;
            rest = &comment[end + 3..];
            continue;
        }
        let end = rest.find('>').ok_or_else(|| excerpt(rest))?;
        let tag = &rest[..=end];
        if !plain_allowed_tag(tag) {
            return Err(excerpt(tag));
        }
        rest = &rest[end + 1..];
    }
    Ok(())
}

/// `<name>`, `</name>` or `<name/>` for an allowed name, with no attributes.
fn plain_allowed_tag(tag: &str) -> bool {
    let inner = &tag[1..tag.len() - 1];
    let inner = inner.strip_prefix('/').unwrap_or(inner);
    let inner = inner.strip_suffix('/').unwrap_or(inner).trim_end();
    !inner.is_empty()
        && inner.chars().all(|c| c.is_ascii_alphanumeric())
        && ALLOWED_TAGS.contains(&inner.to_ascii_lowercase().as_str())
}

fn excerpt(text: &str) -> String {
    let short: String = text.chars().take(40).collect();
    if short.len() < text.len() { format!("{short}…") } else { short }
}

/// Whether `url` is relative or uses one of `schemes` (or `data:image/` when `data_images`).
///
/// Browsers ignore ASCII whitespace and control characters inside a scheme
/// (`java\tscript:`), so those are removed before the scheme is read.
pub fn url_allowed(url: &str, schemes: &[&str], data_images: bool) -> bool {
    let cleaned: String = url.chars().filter(|c| !c.is_ascii_whitespace() && !c.is_control()).collect();
    let Some((scheme, rest)) = cleaned.split_once(':') else { return true };
    let is_scheme = scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c));
    if !is_scheme {
        // `./a:b` or `page?x=a:b` — a relative URL that happens to contain a colon.
        return true;
    }
    let scheme = scheme.to_ascii_lowercase();
    schemes.contains(&scheme.as_str()) || (data_images && scheme == "data" && rest.to_ascii_lowercase().starts_with("image/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_tags_pass_and_everything_else_is_caught() {
        assert!(check_html("<kbd>Ctrl</kbd>+<KBD>C</KBD><br/><br /> a > b <!-- note -->").is_ok());
        assert!(check_html("<details>\n<summary>More</summary>\n\nText\n</details>").is_ok());
        assert_eq!(check_html("<script>alert(1)</script>"), Err("<script>".into()));
        assert_eq!(check_html("<b onclick=\"x()\">hi</b>"), Err("<b onclick=\"x()\">".into()));
        assert_eq!(check_html("<img src=x onerror=alert(1)>"), Err("<img src=x onerror=alert(1)>".into()));
        assert_eq!(check_html("<details open>"), Err("<details open>".into()));
        assert_eq!(check_html("<!-- unclosed"), Err("<!--".into()));
        assert_eq!(check_html("a < b"), Err("< b".into()));
        assert_eq!(check_html("<svg/onload=alert(1)>"), Err("<svg/onload=alert(1)>".into()));
    }

    #[test]
    fn urls() {
        for ok in ["https://x.dev", "mailto:a@b.c", "guide.md#x", "#top", "./a:b", "//cdn.example/x", "tel:+31"] {
            assert!(url_allowed(ok, LINK_SCHEMES, false), "{ok}");
        }
        for bad in ["javascript:alert(1)", "JaVaScRiPt:x", "java\tscript:x", " javascript:x", "vbscript:x", "data:text/html,x", "file:///etc/passwd"] {
            assert!(!url_allowed(bad, LINK_SCHEMES, false), "{bad}");
        }
        assert!(url_allowed("data:image/png;base64,AAAA", IMAGE_SCHEMES, true));
        assert!(!url_allowed("data:text/html;base64,AAAA", IMAGE_SCHEMES, true));
        assert!(!url_allowed("mailto:a@b.c", IMAGE_SCHEMES, true));
    }
}
