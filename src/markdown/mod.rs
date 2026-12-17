//! Markdown → HTML: parsing, heading anchors, syntax highlighting, callouts and link rewriting.

pub mod callouts;
pub mod code;
pub mod headings;
pub mod parser;
pub mod renderer;
pub mod safe;

use std::collections::HashSet;
use std::path::Path;

pub use headings::Heading;
pub use renderer::render;

use crate::diagnostics::Warning;
use crate::input::resolver::LinkResolver;
use crate::navigation::search::Section;

/// Where a document sits, which decides how its ids, links and images are written.
pub struct RenderContext<'a> {
    /// Page id in a documentation site (e.g. `/guide/install`); `None` for a single document.
    pub page_id: Option<&'a str>,
    /// Resolves links to other documents of the site.
    pub links: Option<&'a LinkResolver>,
    /// Path of the document relative to the docs root.
    pub doc_rel: &'a Path,
    /// Directory that relative image paths are resolved against.
    pub base_dir: Option<&'a Path>,
    /// Inline local images as data URIs.
    pub embed_images: bool,
    /// The documentation directory (a single file's own directory). In safe
    /// mode, images are only embedded from inside it.
    pub docs_root: Option<&'a Path>,
    /// Treat the author as untrusted: see [`safe`].
    pub safe: bool,
}

impl RenderContext<'_> {
    /// A context for rendering a standalone Markdown string.
    pub fn standalone() -> RenderContext<'static> {
        RenderContext {
            page_id: None,
            links: None,
            doc_rel: Path::new("document.md"),
            base_dir: None,
            embed_images: false,
            docs_root: None,
            safe: false,
        }
    }
}

/// A rendered document plus everything navigation needs from it.
#[derive(Debug)]
pub struct RenderedDoc {
    pub html: String,
    /// Text of the first level-one heading.
    pub title: Option<String>,
    pub headings: Vec<Heading>,
    /// Plain text split by heading, for the search index.
    pub sections: Vec<Section>,
    /// Markdown Folio could not render as written, with lines relative to the rendered text.
    pub warnings: Vec<Warning>,
    /// Fragments a link can target on this page: heading slugs (without the
    /// page prefix) and `id`/`name` attributes of raw HTML.
    pub anchors: HashSet<String>,
    /// Links to a heading on another page, checked once every page is rendered.
    pub fragment_links: Vec<FragmentLink>,
}

/// A link into another page of a site, such as `install.md#requirements`.
#[derive(Debug, Clone)]
pub struct FragmentLink {
    /// 1-based line of the link, relative to the rendered text.
    pub line: usize,
    /// The URL as written.
    pub url: String,
    /// Page id of the target.
    pub page: String,
    /// Decoded fragment, matched against the target's [`RenderedDoc::anchors`].
    pub fragment: String,
}

impl FragmentLink {
    /// The warning for a fragment `anchors` does not contain, or `None` when it resolves.
    pub fn check(&self, anchors: &HashSet<String>) -> Option<Warning> {
        missing_anchor(&self.fragment, anchors).map(|hint| {
            Warning::at(self.line, format!("broken link: `{}` — the page has no heading `#{}`{hint}", self.url, self.fragment))
        })
    }
}

/// `None` when `fragment` names an anchor; otherwise a did-you-mean hint (possibly empty).
pub(crate) fn missing_anchor(fragment: &str, anchors: &HashSet<String>) -> Option<String> {
    // `#top` scrolls to the top of the page in every browser.
    if fragment.is_empty() || fragment == "top" || anchors.contains(fragment) {
        return None;
    }
    let mut sorted: Vec<&str> = anchors.iter().map(String::as_str).collect();
    sorted.sort_unstable();
    Some(
        crate::utils::did_you_mean(fragment, sorted)
            .map(|slug| format!(" — did you mean `#{slug}`?"))
            .unwrap_or_default(),
    )
}
