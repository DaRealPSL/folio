//! Folio — fast Markdown publishing, beautifully rendered.
//!
//! The pipeline is: resolve input → parse and render Markdown (in parallel) →
//! build navigation and the search index → assemble one self-contained HTML file.

pub mod cli;
pub mod config;
pub mod diagnostics;
pub mod error;
pub mod input;
pub mod markdown;
pub mod navigation;
pub mod output;
pub mod theme;
pub mod utils;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rayon::prelude::*;

pub use config::Settings;
pub use diagnostics::{Diagnostic, Warning};
pub use error::{Error, Result};

use input::resolver::{LinkResolver, Source};
use markdown::RenderContext;
use navigation::sidebar::NavEntry;
use output::assembler::{self, PageLink, PageView, SiteView};

/// The result of generating a site, before it is written to disk.
#[derive(Debug)]
pub struct Generated {
    pub html: String,
    pub title: String,
    pub pages: usize,
    pub is_site: bool,
    /// Markdown that was rendered with a fallback, in page order.
    pub warnings: Vec<Diagnostic>,
}

/// Summary of a completed build.
#[derive(Debug)]
pub struct BuildReport {
    pub output: PathBuf,
    pub pages: usize,
    pub bytes: usize,
    pub elapsed: Duration,
    pub warnings: Vec<Diagnostic>,
}

/// Render a single Markdown string into a complete, self-contained HTML document.
pub fn render_markdown(markdown: &str, settings: &Settings) -> Result<String> {
    let doc = input::document::Document::from_string(markdown, "document.md");
    Ok(generate_single(&doc, None, settings)?.html)
}

/// Generate HTML for a Markdown file or a directory of Markdown files.
pub fn generate(input: &Path, settings: &Settings) -> Result<Generated> {
    match input::resolver::resolve(input, settings)? {
        Source::File(doc) => {
            let base = doc.source.parent().map(Path::to_path_buf);
            generate_single(&doc, base.as_deref(), settings)
        }
        Source::Directory { root, documents } => generate_site(&root, &documents, settings),
    }
}

/// Generate and write the output file.
pub fn build(input: &Path, settings: &Settings) -> Result<BuildReport> {
    let started = Instant::now();
    let output = match &settings.output {
        Some(path) => path.clone(),
        None => default_output(input),
    };
    check_output(input, &output)?;
    let generated = generate(input, settings)?;
    if settings.strict && !generated.warnings.is_empty() {
        return Err(Error::Strict(generated.warnings));
    }
    output::writer::write(&output, &generated.html)?;
    Ok(BuildReport {
        output,
        pages: generated.pages,
        bytes: generated.html.len(),
        elapsed: started.elapsed(),
        warnings: generated.warnings,
    })
}

/// Refuse output paths that cannot be written or would destroy a source file.
fn check_output(input: &Path, output: &Path) -> Result<()> {
    if output.is_dir() {
        return Err(Error::OutputIsDirectory(output.to_path_buf()));
    }
    // The nearest existing ancestor must be a directory for the writer to create the rest.
    let existing = output.ancestors().skip(1).filter(|p| !p.as_os_str().is_empty()).find(|p| p.exists());
    if let Some(blocker) = existing.filter(|p| !p.is_dir()) {
        return Err(Error::OutputParentIsFile { output: output.to_path_buf(), blocker: blocker.to_path_buf() });
    }
    let (Ok(input), Ok(target)) = (input.canonicalize(), output.canonicalize()) else {
        // The output does not exist yet, so it cannot be a source file.
        return Ok(());
    };
    let overwrites_source = if input.is_dir() {
        target.starts_with(&input) && input::discovery::is_markdown(&target)
    } else {
        target == input
    };
    if overwrites_source {
        return Err(Error::OutputIsInput(output.to_path_buf()));
    }
    Ok(())
}

/// `README.md` → `README.html`, `./docs` → `docs.html` (in the working directory).
pub fn default_output(input: &Path) -> PathBuf {
    let resolved = input.canonicalize().unwrap_or_else(|_| input.to_path_buf());
    let stem = if resolved.is_dir() {
        resolved.file_name()
    } else {
        resolved.file_stem()
    };
    let stem = stem.and_then(|s| s.to_str()).unwrap_or("index");
    PathBuf::from(format!("{stem}.html"))
}

/// Front matter and rendering warnings of a document, with lines counted from the top of its file.
fn diagnostics(doc: &input::document::Document, rendered: &markdown::RenderedDoc) -> Vec<Diagnostic> {
    let front = doc.warnings.iter().cloned();
    let body = rendered.warnings.iter().map(|w| w.clone().offset(doc.line_offset));
    front
        .chain(body)
        .map(|warning| Diagnostic { path: doc.source.clone(), warning })
        .collect()
}

fn generate_single(
    doc: &input::document::Document,
    base_dir: Option<&Path>,
    settings: &Settings,
) -> Result<Generated> {
    let ctx = RenderContext {
        page_id: None,
        links: None,
        doc_rel: &doc.rel,
        base_dir,
        embed_images: settings.embed_images,
        docs_root: base_dir,
        safe: settings.safe,
    };
    let rendered = markdown::render(&doc.content, &ctx);
    let warnings = diagnostics(doc, &rendered);
    let title = settings
        .title
        .clone()
        .or_else(|| doc.meta.title.clone())
        .or_else(|| rendered.title.clone())
        .unwrap_or_else(|| utils::paths::title_from_path(&doc.rel));

    let search_json = settings
        .search
        .then(|| navigation::search::build_index(&[(title.as_str(), "", &rendered.sections)]));

    let view = SiteView {
        is_site: false,
        site_title: title.clone(),
        description: settings
            .description
            .clone()
            .or_else(|| doc.meta.description.clone()),
        pages: vec![PageView {
            id: String::new(),
            title: title.clone(),
            html: rendered.html,
            toc: navigation::toc::render(&rendered.headings, settings.toc_depth),
            prev: None,
            next: None,
        }],
        sidebar: String::new(),
        search_json,
    };
    let html = assembler::assemble(view, settings)?;
    Ok(Generated { html, title, pages: 1, is_site: false, warnings })
}

/// Report links to headings that do not exist on the page they point at.
fn check_fragment_links(ids: &[String], rendered: &mut [markdown::RenderedDoc]) {
    let index: std::collections::HashMap<&str, usize> =
        ids.iter().enumerate().map(|(i, id)| (id.as_str(), i)).collect();
    let found: Vec<Vec<Warning>> = rendered
        .iter()
        .map(|r| {
            r.fragment_links
                .iter()
                .filter_map(|link| link.check(&rendered[*index.get(link.page.as_str())?].anchors))
                .collect()
        })
        .collect();
    for (r, mut broken) in rendered.iter_mut().zip(found) {
        if !broken.is_empty() {
            r.warnings.append(&mut broken);
            r.warnings.sort_by_key(|w| w.line);
        }
    }
}

fn generate_site(
    root: &Path,
    documents: &[input::document::Document],
    settings: &Settings,
) -> Result<Generated> {
    let ids = input::resolver::assign_page_ids(documents);
    let links = LinkResolver::new(root, documents, &ids);

    // Parsing, highlighting and rendering dominate build time: do them in parallel.
    let mut rendered: Vec<markdown::RenderedDoc> = documents
        .par_iter()
        .zip(ids.par_iter())
        .map(|(doc, id)| {
            let base = doc.source.parent();
            let ctx = RenderContext {
                page_id: Some(id),
                links: Some(&links),
                doc_rel: &doc.rel,
                base_dir: base,
                embed_images: settings.embed_images,
                docs_root: Some(root),
                safe: settings.safe,
            };
            markdown::render(&doc.content, &ctx)
        })
        .collect();
    check_fragment_links(&ids, &mut rendered);
    let warnings: Vec<Diagnostic> =
        documents.iter().zip(&rendered).flat_map(|(doc, r)| diagnostics(doc, r)).collect();

    let titles: Vec<String> = documents
        .iter()
        .zip(&rendered)
        .map(|(doc, r)| {
            doc.meta
                .title
                .clone()
                .or_else(|| r.title.clone())
                .unwrap_or_else(|| utils::paths::title_from_path(&doc.rel))
        })
        .collect();

    let entries: Vec<NavEntry> = documents
        .iter()
        .enumerate()
        .map(|(i, doc)| NavEntry {
            rel: &doc.rel,
            id: &ids[i],
            title: &titles[i],
            order: doc.meta.order,
        })
        .collect();
    let nav = navigation::sidebar::build(&entries);

    let site_title = settings
        .title
        .clone()
        .or_else(|| {
            // A root index page names the site.
            nav.order.first().filter(|&&i| ids[i] == "/").map(|&i| titles[i].clone())
        })
        .unwrap_or_else(|| {
            let dir = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
            utils::paths::title_from_path(Path::new(dir.file_name().unwrap_or_default()))
        });

    let search_json = settings.search.then(|| {
        let sources: Vec<(&str, &str, &[navigation::search::Section])> = nav
            .order
            .iter()
            .map(|&i| (titles[i].as_str(), ids[i].as_str(), rendered[i].sections.as_slice()))
            .collect();
        navigation::search::build_index(&sources)
    });

    let link = |i: usize| PageLink { id: ids[i].clone(), title: titles[i].clone() };
    let mut rendered: Vec<Option<markdown::RenderedDoc>> = rendered.into_iter().map(Some).collect();
    let pages: Vec<PageView> = nav
        .order
        .iter()
        .enumerate()
        .map(|(pos, &i)| {
            let r = rendered[i].take().expect("each page is placed once");
            PageView {
                id: ids[i].clone(),
                title: titles[i].clone(),
                toc: navigation::toc::render(&r.headings, settings.toc_depth),
                html: r.html,
                prev: pos.checked_sub(1).map(|p| link(nav.order[p])),
                next: nav.order.get(pos + 1).map(|&n| link(n)),
            }
        })
        .collect();

    let count = pages.len();
    let view = SiteView {
        is_site: true,
        site_title: site_title.clone(),
        description: settings.description.clone(),
        pages,
        sidebar: nav.html,
        search_json,
    };
    let html = assembler::assemble(view, settings)?;
    Ok(Generated { html, title: site_title, pages: count, is_site: true, warnings })
}
