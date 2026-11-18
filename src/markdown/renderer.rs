use std::path::Path;

use base64::Engine;
use comrak::nodes::NodeValue;
use comrak::{format_html, Arena, Node};

use super::{callouts, code, headings, parser, RenderContext, RenderedDoc};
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
    let (headings, sections) = headings::process(&arena, root, ctx.page_id);
    code::process(root);
    callouts::process(&arena, root);
    rewrite_urls(root, ctx);

    let mut html = String::with_capacity(markdown.len() * 2);
    format_html(root, &options, &mut html).expect("writing to a String cannot fail");

    let title = headings.iter().find(|h| h.level == 1).map(|h| h.text.clone());
    RenderedDoc { html, title, headings, sections }
}

/// Point links at in-file routes and embed local images.
fn rewrite_urls<'a>(root: Node<'a>, ctx: &RenderContext) {
    for node in root.descendants() {
        let mut ast = node.data.borrow_mut();
        match &mut ast.value {
            NodeValue::Link(link) => {
                if let Some(url) = rewrite_link(&link.url, ctx) {
                    link.url = url;
                }
            }
            NodeValue::Image(image) if ctx.embed_images => {
                if let Some(uri) = ctx.base_dir.and_then(|dir| embed_image(dir, &image.url)) {
                    image.url = uri;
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

fn embed_image(base_dir: &Path, url: &str) -> Option<String> {
    if url.is_empty() || url.starts_with('/') || url.starts_with('#') || has_scheme(url) {
        return None;
    }
    let relative = url.split(['?', '#']).next()?.replace("%20", " ");
    let path = base_dir.join(relative);
    let mime = match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "ico" => "image/x-icon",
        _ => return None,
    };
    if std::fs::metadata(&path).ok()?.len() > MAX_EMBED_BYTES {
        return None;
    }
    let bytes = std::fs::read(&path).ok()?;
    let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
    Some(format!("data:{mime};base64,{encoded}"))
}
