use std::collections::BTreeMap;
use std::path::{Component, Path};

use crate::utils::{escape_html, paths};

/// A page as the sidebar sees it.
pub struct NavEntry<'a> {
    pub rel: &'a Path,
    pub id: &'a str,
    pub title: &'a str,
    /// Explicit position from front matter.
    pub order: Option<i64>,
}

pub struct Navigation {
    /// Sidebar markup.
    pub html: String,
    /// Indices into the entries, in reading order.
    pub order: Vec<usize>,
}

/// Explicit order first (front matter, then a numeric `01-` prefix), then by name.
type SortKey = (i64, String);

#[derive(Default)]
struct Dir {
    index: Option<usize>,
    pages: Vec<(SortKey, usize)>,
    dirs: BTreeMap<String, Dir>,
}

/// Build the sidebar tree from the directory layout.
///
/// Within a directory the index page comes first, followed by pages and
/// sub-directories sorted together.
pub fn build(entries: &[NavEntry]) -> Navigation {
    let mut root = Dir::default();
    for (i, entry) in entries.iter().enumerate() {
        let mut dir = &mut root;
        let components: Vec<String> = entry
            .rel
            .components()
            .filter_map(|c| match c {
                Component::Normal(name) => Some(name.to_string_lossy().into_owned()),
                _ => None,
            })
            .collect();
        let Some((file, parents)) = components.split_last() else { continue };
        for parent in parents {
            dir = dir.dirs.entry(parent.clone()).or_default();
        }
        let stem = Path::new(file).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        // The page that owns the directory's own route is its index.
        let dir_slug = paths::slug_for(&entry.rel.with_file_name("index.md"));
        let is_index = paths::is_index_stem(&stem) && entry.id.trim_start_matches('/') == dir_slug;
        if is_index && dir.index.is_none() {
            dir.index = Some(i);
        } else {
            dir.pages.push((sort_key(&stem, entry.order), i));
        }
    }

    let mut nav = Navigation { html: String::new(), order: Vec::with_capacity(entries.len()) };
    render_dir(&root, entries, 0, &mut nav);
    nav
}

fn sort_key(name: &str, explicit: Option<i64>) -> SortKey {
    let (prefix, rest) = paths::split_order_prefix(name);
    (explicit.or(prefix).unwrap_or(i64::MAX), rest.to_lowercase())
}

enum Item<'a> {
    Page(usize),
    Dir(&'a str, &'a Dir),
}

fn render_dir(dir: &Dir, entries: &[NavEntry], depth: usize, nav: &mut Navigation) {
    let mut items: Vec<(SortKey, Item)> = dir.pages.iter().map(|(key, i)| (key.clone(), Item::Page(*i))).collect();
    for (name, sub) in &dir.dirs {
        let explicit = sub.index.and_then(|i| entries[i].order);
        items.push((sort_key(name, explicit), Item::Dir(name, sub)));
    }
    items.sort_by(|a, b| a.0.cmp(&b.0));

    nav.html.push_str(if depth == 0 { "<ul class=\"nav\">" } else { "<ul>" });
    if let Some(index) = dir.index {
        push_link(index, entries, nav);
    }
    for (_, item) in items {
        match item {
            Item::Page(i) => push_link(i, entries, nav),
            Item::Dir(name, sub) => {
                nav.html.push_str("<li class=\"nav-group\"><span class=\"nav-label\">");
                nav.html.push_str(&escape_html(&paths::title_from_name(name)));
                nav.html.push_str("</span>");
                render_dir(sub, entries, depth + 1, nav);
                nav.html.push_str("</li>");
            }
        }
    }
    nav.html.push_str("</ul>");
}

fn push_link(i: usize, entries: &[NavEntry], nav: &mut Navigation) {
    let entry = &entries[i];
    nav.order.push(i);
    nav.html.push_str(&format!(
        "<li><a href=\"#{}\">{}</a></li>",
        escape_html(entry.id),
        escape_html(entry.title)
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orders_index_first_then_prefixes_then_names() {
        let raw = [
            ("zebra.md", "/zebra", None),
            ("02-guide/02-usage.md", "/guide/usage", None),
            ("02-guide/01-install.md", "/guide/install", None),
            ("02-guide/index.md", "/guide", None),
            ("index.md", "/", None),
            ("01-intro.md", "/intro", None),
            ("late.md", "/late", Some(0)),
        ];
        let entries: Vec<NavEntry> = raw
            .iter()
            .map(|(rel, id, order)| NavEntry { rel: Path::new(rel), id, title: id, order: *order })
            .collect();
        let nav = build(&entries);
        let ids: Vec<&str> = nav.order.iter().map(|&i| entries[i].id).collect();
        assert_eq!(ids, ["/", "/late", "/intro", "/guide", "/guide/install", "/guide/usage", "/zebra"]);
        assert!(nav.html.contains("<span class=\"nav-label\">Guide</span>"));
    }
}
