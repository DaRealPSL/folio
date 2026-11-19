use std::path::Path;

use base64::Engine;
use comrak::nodes::NodeValue;
use comrak::{format_html, Arena, Node};

use super::{callouts, code, headings, parser, RenderContext, RenderedDoc};
use crate::diagnostics::Warning;
use crate::input::resolver::has_scheme;

/// Local images above this size are linked rather than embedded.
const MAX_EMBED_BYTES: u64 = 8 * 1024 * 1024;

/// Render a Markdown document to an HTML fragment.
pub fn render(markdown: &str, ctx: &RenderContext) -> RenderedDoc {
    let arena = Arena::new();
    let options = parser::options();
    let root = parser::parse(&arena, markdown, &options);

    // Order matters: search text is collected from code blocks before they
    // are replaced by highlighted HTML.
    let mut warnings = Vec::new();
    let (headings, sections) = headings::process(&arena, root, ctx.page_id);
    code::process(root, &mut warnings);
    callouts::process(&arena, root, &mut warnings);
    rewrite_urls(root, ctx, &mut warnings);
    warnings.sort_by_key(|w| w.line);

    let mut html = String::with_capacity(markdown.len() * 2);
    format_html(root, &options, &mut html).expect("writing to a String cannot fail");

    let title = headings.iter().find(|h| h.level == 1).map(|h| h.text.clone());
    RenderedDoc { html, title, headings, sections, warnings }
}

/// Point links at in-file routes and embed local images.
fn rewrite_urls<'a>(root: Node<'a>, ctx: &RenderContext, warnings: &mut Vec<Warning>) {
    for node in root.descendants() {
        let mut ast = node.data.borrow_mut();
        let line = ast.sourcepos.start.line;
        match &mut ast.value {
            NodeValue::Link(link) => match rewrite_link(&link.url, ctx) {
                Some(url) => link.url = url,
                None => {
                    if ctx.links.is_some() && links_to_markdown(&link.url) {
                        warnings.push(Warning::at(
                            line,
                            format!("broken link: `{}` is not a page of this site", link.url),
                        ));
                    }
                }
            },
            NodeValue::Image(image) => {
                let Some(dir) = ctx.base_dir else { continue };
                match local_image(dir, &image.url, ctx.embed_images) {
                    Ok(Some(uri)) => image.url = uri,
                    Ok(None) => {}
                    Err(problem) => warnings.push(Warning::at(line, format!("image `{}` {problem}", image.url))),
                }
            }
            _ => {}
        }
    }
}

fn rewrite_link(url: &str, ctx: &RenderContext) -> Option<String> {
    let page_id = ctx.page_id?;
    if let Some(fragment) = url.strip_prefix('#') {
        // Heading ids are namespaced by page inside a site.
        return (!fragment.is_empty() && !fragment.starts_with('/')).then(|| format!("#{page_id}:{fragment}"));
    }
    ctx.links?.resolve(ctx.doc_rel, url)
}

/// A relative link to a Markdown file, which should resolve to a page of the site.
fn links_to_markdown(url: &str) -> bool {
    if url.starts_with('/') || url.starts_with('#') || has_scheme(url) {
        return false;
    }
    let path = url.split(['?', '#']).next().unwrap_or(url).to_ascii_lowercase();
    path.ends_with(".md") || path.ends_with(".markdown")
}

/// Check a local image and, when `embed` is set, inline it as a data URI.
///
/// `Ok(None)` leaves the URL alone (remote images, or embedding is off);
/// `Err` describes why a local image is missing or could not be embedded.
fn local_image(base_dir: &Path, url: &str, embed: bool) -> Result<Option<String>, String> {
    if url.is_empty() || url.starts_with('/') || url.starts_with('#') || has_scheme(url) {
        return Ok(None);
    }
    let relative = url.split(['?', '#']).next().unwrap_or(url).replace("%20", " ");
    let path = base_dir.join(&relative);
    let metadata = std::fs::metadata(&path).map_err(|_| match base_dir.as_os_str().is_empty() {
        true => "not found".to_string(),
        false => format!("not found at {}", path.display()),
    })?;
    if !embed {
        return Ok(None);
    }
    let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let mime = match extension.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "ico" => "image/x-icon",
        _ => return Err("has an unsupported format and was linked instead of embedded".to_string()),
    };
    if metadata.len() > MAX_EMBED_BYTES {
        return Err(format!(
            "is larger than {} MB and was linked instead of embedded",
            MAX_EMBED_BYTES / (1024 * 1024)
        ));
    }
    let bytes = std::fs::read(&path).map_err(|e| format!("could not be read: {e}"))?;
    let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
    Ok(Some(format!("data:{mime};base64,{encoded}")))
}
