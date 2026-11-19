use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use rayon::prelude::*;

use super::discovery;
use super::document::Document;
use crate::config::Settings;
use crate::error::{Error, Result};
use crate::utils::paths;

/// What the user pointed Folio at.
#[derive(Debug)]
pub enum Source {
    File(Document),
    Directory { root: PathBuf, documents: Vec<Document> },
}

pub fn resolve(input: &Path, settings: &Settings) -> Result<Source> {
    if input.is_file() {
        let name = input.file_name().map(PathBuf::from).unwrap_or_else(|| input.to_path_buf());
        return Ok(Source::File(Document::load(input, &name)?));
    }
    if !input.is_dir() {
        return Err(Error::InputNotFound(input.to_path_buf()));
    }

    let files = discovery::discover(input, &settings.exclude)?;
    let loaded: Vec<Document> = files
        .par_iter()
        .map(|rel| Document::load(&input.join(rel), rel))
        .collect::<Result<Vec<_>>>()?;
    let found = loaded.len();
    let documents: Vec<Document> = loaded.into_iter().filter(|doc| !doc.meta.draft).collect();
    if documents.is_empty() {
        return Err(Error::NoMarkdown { path: input.to_path_buf(), drafts: found });
    }
    Ok(Source::Directory { root: input.to_path_buf(), documents })
}

/// Give every document a unique page id: `/` for the root index, `/guide/install` otherwise.
pub fn assign_page_ids(documents: &[Document]) -> Vec<String> {
    // `index.md` claims a directory's slug ahead of `README.md`.
    let mut by_priority: Vec<usize> = (0..documents.len()).collect();
    by_priority.sort_by_key(|&i| {
        let stem = documents[i].rel.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        !stem.eq_ignore_ascii_case("index")
    });

    let mut taken = HashSet::new();
    let mut ids = vec![String::new(); documents.len()];
    for i in by_priority {
        let base = format!("/{}", paths::slug_for(&documents[i].rel));
        let mut id = base.clone();
        let mut n = 2;
        while !taken.insert(id.clone()) {
            id = if base == "/" { format!("/readme-{n}") } else { format!("{base}-{n}") };
            n += 1;
        }
        ids[i] = id;
    }
    ids
}

/// Rewrites links between Markdown files into in-page routes.
#[derive(Debug)]
pub struct LinkResolver {
    pages: HashMap<PathBuf, String>,
}

impl LinkResolver {
    pub fn new(documents: &[Document], ids: &[String]) -> Self {
        let pages = documents.iter().zip(ids).map(|(doc, id)| (doc.rel.clone(), id.clone())).collect();
        LinkResolver { pages }
    }

    /// Resolve `url`, as written in the document at `from`, to a `#/page:heading` route.
    /// Returns `None` for external links and files that are not part of the site.
    pub fn resolve(&self, from: &Path, url: &str) -> Option<String> {
        if url.is_empty() || url.starts_with('/') || has_scheme(url) {
            return None;
        }
        let (path, fragment) = match url.split_once('#') {
            Some((path, fragment)) => (path, Some(fragment)),
            None => (url, None),
        };
        let path = path.split('?').next().unwrap_or(path).replace("%20", " ");
        let dir = from.parent().unwrap_or(Path::new(""));
        let target = paths::normalize(&dir.join(&path))?;

        let candidates = [
            target.clone(),
            target.join("index.md"),
            target.join("README.md"),
            PathBuf::from(format!("{}.md", target.display())),
        ];
        let id = candidates.iter().find_map(|candidate| self.pages.get(candidate))?;
        Some(match fragment {
            Some(fragment) if !fragment.is_empty() => format!("#{id}:{fragment}"),
            _ => format!("#{id}"),
        })
    }
}

/// `https:`, `mailto:`, `data:` and friends.
pub fn has_scheme(url: &str) -> bool {
    match url.split_once(':') {
        Some((scheme, _)) => {
            scheme.len() > 1
                && scheme.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
                && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        }
        None => url.starts_with("//"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn docs(paths: &[&str]) -> Vec<Document> {
        paths.iter().map(|p| Document::from_string("", p)).collect()
    }

    #[test]
    fn page_ids() {
        let documents = docs(&["index.md", "01-guide/README.md", "01-guide/02-Install Steps.md", "README.md"]);
        let ids = assign_page_ids(&documents);
        assert_eq!(ids, ["/", "/guide", "/guide/install-steps", "/readme-2"]);
    }

    #[test]
    fn resolves_relative_links() {
        let documents = docs(&["index.md", "guide/index.md", "guide/install.md", "api/types.md"]);
        let ids = assign_page_ids(&documents);
        let links = LinkResolver::new(&documents, &ids);
        let from = Path::new("guide/install.md");
        assert_eq!(links.resolve(from, "../api/types.md#enums").as_deref(), Some("#/api/types:enums"));
        assert_eq!(links.resolve(from, "./index.md").as_deref(), Some("#/guide"));
        assert_eq!(links.resolve(from, "../index.md").as_deref(), Some("#/"));
        assert_eq!(links.resolve(Path::new("index.md"), "guide/").as_deref(), Some("#/guide"));
        assert_eq!(links.resolve(from, "https://example.com/a.md"), None);
        assert_eq!(links.resolve(from, "../../outside.md"), None);
        assert_eq!(links.resolve(from, "missing.md"), None);
    }
}
