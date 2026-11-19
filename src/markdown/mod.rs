//! Markdown → HTML: parsing, heading anchors, syntax highlighting, callouts and link rewriting.

pub mod callouts;
pub mod code;
pub mod headings;
pub mod parser;
pub mod renderer;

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
}
