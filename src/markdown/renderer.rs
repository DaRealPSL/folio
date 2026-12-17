use std::collections::HashSet;
use std::path::Path;

use base64::Engine;
use comrak::nodes::NodeValue;
use comrak::{format_html, Arena, Node};

use super::{callouts, code, headings, missing_anchor, parser, safe, FragmentLink, RenderContext, RenderedDoc};
use crate::diagnostics::Warning;
use crate::input::resolver::has_scheme;
use crate::utils::paths;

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
    if ctx.safe {
        safe::sanitize_html(root, &mut warnings);
    }
    let (headings, sections) = headings::process(&arena, root, ctx.page_id);
    code::process(root, &mut warnings);
    callouts::process(&arena, root, &mut warnings);
    let anchors = collect_anchors(root, &headings, ctx.page_id);
    let fragment_links = rewrite_urls(root, ctx, &anchors, &mut warnings);
    if ctx.safe {
        safe::sanitize_urls(root, &mut warnings);
    }
    warnings.sort_by_key(|w| w.line);

    let mut html = String::with_capacity(markdown.len() * 2);
    format_html(root, &options, &mut html).expect("writing to a String cannot fail");

    let title = headings.iter().find(|h| h.level == 1).map(|h| h.text.clone());
    RenderedDoc { html, title, headings, sections, warnings, anchors, fragment_links }
}

/// Every fragment a link may target on this page.
fn collect_anchors<'a>(root: Node<'a>, headings: &[headings::Heading], page_id: Option<&str>) -> HashSet<String> {
    let prefix = page_id.map(|page| format!("{page}:"));
    let mut anchors: HashSet<String> = headings
        .iter()
        .map(|h| match &prefix {
            Some(prefix) => h.id.strip_prefix(prefix.as_str()).unwrap_or(&h.id).to_string(),
            None => h.id.clone(),
        })
        .collect();
    for node in root.descendants() {
        match &node.data.borrow().value {
            NodeValue::HtmlBlock(block) => anchors.extend(html_ids(&block.literal)),
            NodeValue::HtmlInline(html) => anchors.extend(html_ids(html)),
            _ => {}
        }
    }
    anchors
}

/// Values of `id` and `name` attributes in a fragment of raw HTML.
fn html_ids(html: &str) -> Vec<String> {
    let mut ids = Vec::new();
    for attr in ["id=", "name="] {
        let mut rest = html;
        while let Some(at) = rest.find(attr) {
            let preceded_by_space = rest[..at].ends_with(|c: char| c.is_whitespace());
            rest = &rest[at + attr.len()..];
            let Some(quote) = rest.chars().next().filter(|&q| q == '"' || q == '\'') else { continue };
            let Some(end) = rest[1..].find(quote) else { break };
            if preceded_by_space {
                ids.push(rest[1..=end].to_string());
            }
            rest = &rest[end + 1..];
        }
    }
    ids
}

/// Point links at in-file routes, embed local images and report links and
/// images that lead nowhere. Returns links into other pages, whose headings are
/// only known once every page is rendered.
fn rewrite_urls<'a>(
    root: Node<'a>,
    ctx: &RenderContext,
    anchors: &HashSet<String>,
    warnings: &mut Vec<Warning>,
) -> Vec<FragmentLink> {
    let mut fragment_links = Vec::new();
    for node in root.descendants() {
        let mut ast = node.data.borrow_mut();
        let line = ast.sourcepos.start.line;
        match &mut ast.value {
            NodeValue::Link(link) => {
                if link.url.trim().is_empty() {
                    warnings.push(Warning::at(line, "link has an empty target, so it leads nowhere"));
                    continue;
                }
                if let Some(fragment) = link.url.strip_prefix('#').filter(|f| !f.starts_with('/')) {
                    let fragment = paths::percent_decode(fragment);
                    if let Some(hint) = missing_anchor(&fragment, anchors) {
                        warnings.push(Warning::at(
                            line,
                            format!("broken link: `{}` — no heading `#{fragment}` on this page{hint}", link.url),
                        ));
                    }
                }
                match rewrite_link(&link.url, ctx) {
                    Some(route) => {
                        if !link.url.starts_with('#') {
                            fragment_links.extend(cross_page_fragment(line, &link.url, &route));
                        }
                        link.url = route;
                    }
                    None => {
                        if let Some(problem) = local_link_problem(&link.url, ctx) {
                            warnings.push(Warning::at(line, format!("broken link: `{}` {problem}", link.url)));
                        }
                    }
                }
            }
            NodeValue::Image(image) => {
                let Some(dir) = ctx.base_dir else { continue };
                if image.url.trim().is_empty() {
                    warnings.push(Warning::at(line, "image has an empty path, so nothing is shown"));
                    continue;
                }
                let confine = ctx.docs_root.filter(|_| ctx.safe);
                match local_image(dir, &image.url, ctx.embed_images, confine) {
                    Ok(Some(uri)) => image.url = uri,
                    Ok(None) => {}
                    Err(problem) => warnings.push(Warning::at(line, format!("image `{}` {problem}", image.url))),
                }
            }
            _ => {}
        }
    }
    fragment_links
}

/// A link resolved to `#page:fragment`, to be checked against that page's headings.
fn cross_page_fragment(line: usize, url: &str, route: &str) -> Option<FragmentLink> {
    // Page ids are slugs and never contain `:`.
    let (page, fragment) = route.strip_prefix('#')?.split_once(':')?;
    Some(FragmentLink {
        line,
        url: url.to_string(),
        page: page.to_string(),
        fragment: paths::percent_decode(fragment),
    })
}

/// Why a relative link that is not a page route leads nowhere, if it does.
fn local_link_problem(url: &str, ctx: &RenderContext) -> Option<String> {
    if url.starts_with('/') || url.starts_with('#') || has_scheme(url) {
        return None;
    }
    if let Some(links) = ctx.links.filter(|_| links_to_markdown(url)) {
        return Some(links.explain_unresolved(ctx.doc_rel, url));
    }
    let dir = ctx.base_dir?;
    let path = dir.join(paths::url_path(url));
    (!path.exists()).then(|| not_found(dir, &path))
}

fn not_found(base_dir: &Path, path: &Path) -> String {
    if base_dir.as_os_str().is_empty() {
        "not found".to_string()
    } else {
        format!("not found at {}", path.display())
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
    let path = paths::url_path(url).to_ascii_lowercase();
    path.ends_with(".md") || path.ends_with(".markdown")
}

/// Check a local image and, when `embed` is set, inline it as a data URI.
///
/// `Ok(None)` leaves the URL alone (remote images, or embedding is off);
/// `Err` describes why a local image is missing or could not be embedded.
///
/// With `confine` set (safe mode), a file is embedded only if it resolves —
/// after following symbolic links — inside that directory.
fn local_image(base_dir: &Path, url: &str, embed: bool, confine: Option<&Path>) -> Result<Option<String>, String> {
    if url.is_empty() || url.starts_with('/') || url.starts_with('#') || has_scheme(url) {
        return Ok(None);
    }
    let path = base_dir.join(paths::url_path(url));
    let metadata = std::fs::metadata(&path).map_err(|_| not_found(base_dir, &path))?;
    if metadata.is_dir() {
        return Err(format!("is a directory ({}), not an image file", path.display()));
    }
    if !embed {
        return Ok(None);
    }
    if let Some(root) = confine {
        let inside = match (root.canonicalize(), path.canonicalize()) {
            (Ok(root), Ok(file)) => file.starts_with(root),
            _ => false,
        };
        if !inside {
            return Err(format!(
                "resolves outside the documentation directory ({}); safe mode only embeds files inside it",
                root.display()
            ));
        }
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
