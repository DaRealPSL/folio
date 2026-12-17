use std::path::{Component, Path, PathBuf};

/// Split a leading ordering prefix off a file or directory name:
/// `01-intro` → `(Some(1), "intro")`.
pub fn split_order_prefix(name: &str) -> (Option<i64>, &str) {
    let digits = name.chars().take_while(char::is_ascii_digit).count();
    if digits == 0 || digits > 9 {
        return (None, name);
    }
    let rest = &name[digits..];
    match rest.chars().next() {
        Some('-' | '_' | '.' | ' ') if rest.len() > 1 => (name[..digits].parse().ok(), &rest[1..]),
        _ => (None, name),
    }
}

/// GitHub-style slug: lowercase, alphanumerics kept, whitespace becomes `-`.
pub fn slugify(text: &str) -> String {
    let mut slug = String::with_capacity(text.len());
    for c in text.trim().chars() {
        if c.is_alphanumeric() {
            slug.extend(c.to_lowercase());
        } else if c == '-' || c == '_' {
            slug.push(c);
        } else if c.is_whitespace() {
            slug.push('-');
        }
    }
    slug
}

/// Whether a file stem marks the landing page of its directory.
pub fn is_index_stem(stem: &str) -> bool {
    stem.eq_ignore_ascii_case("index") || stem.eq_ignore_ascii_case("readme")
}

/// URL slug for a document path relative to the docs root:
/// `02-guide/01-install.md` → `guide/install`, `guide/index.md` → `guide`.
pub fn slug_for(rel: &Path) -> String {
    let mut parts: Vec<String> = Vec::new();
    let count = rel.components().count();
    for (i, component) in rel.components().enumerate() {
        let Component::Normal(os) = component else { continue };
        let name = os.to_string_lossy();
        if i + 1 == count {
            let stem = Path::new(&*name).file_stem().map(|s| s.to_string_lossy()).unwrap_or_default();
            if is_index_stem(&stem) {
                continue;
            }
            parts.push(slugify(split_order_prefix(&stem).1));
        } else {
            parts.push(slugify(split_order_prefix(&name).1));
        }
    }
    parts.retain(|p| !p.is_empty());
    parts.join("/")
}

/// Human title from a file or directory name: `01-getting_started.md` → `Getting Started`.
pub fn title_from_path(path: &Path) -> String {
    let stem = path.file_stem().map(|s| s.to_string_lossy()).unwrap_or_default();
    title_from_name(&stem)
}

pub fn title_from_name(name: &str) -> String {
    let name = split_order_prefix(name).1;
    let words: Vec<String> = name
        .split(|c: char| c == '-' || c == '_' || c.is_whitespace())
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut chars = w.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().chain(chars).collect(),
                None => String::new(),
            }
        })
        .collect();
    if words.is_empty() { "Untitled".to_string() } else { words.join(" ") }
}

/// The path part of a URL: query and fragment removed, `%XX` escapes decoded.
pub fn url_path(url: &str) -> String {
    percent_decode(url.split(['?', '#']).next().unwrap_or(url))
}

/// Decode `%XX` escapes. Text that does not decode to UTF-8 is returned unchanged.
pub fn percent_decode(text: &str) -> String {
    if !text.contains('%') {
        return text.to_string();
    }
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |b: u8| (b as char).to_digit(16);
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push((hi * 16 + lo) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_string())
}

/// How a document in `from_dir` would link to `to`; both are relative to the same root.
/// `guide` → `api/types.md` gives `../api/types.md`.
pub fn relative_link(from_dir: &Path, to: &Path) -> String {
    let from: Vec<_> = from_dir.components().collect();
    let target: Vec<_> = to.components().collect();
    let common = from.iter().zip(&target).take_while(|(a, b)| a == b).count();
    let mut parts: Vec<String> = vec!["..".to_string(); from.len() - common];
    parts.extend(target[common..].iter().map(|c| c.as_os_str().to_string_lossy().into_owned()));
    parts.join("/")
}

/// Lexically normalize a path, resolving `.` and `..` without touching the filesystem.
/// Returns `None` if the path escapes its root.
pub fn normalize(path: &Path) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    return None;
                }
            }
            Component::Normal(part) => out.push(part),
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_urls() {
        assert_eq!(url_path("My%20Notes/caf%C3%A9.png?v=2#top"), "My Notes/café.png");
        assert_eq!(percent_decode("100%"), "100%");
        assert_eq!(percent_decode("%zz%4"), "%zz%4");
        assert_eq!(percent_decode("%FF"), "%FF", "invalid UTF-8 is left alone");
    }

    #[test]
    fn relative_links() {
        assert_eq!(relative_link(Path::new("guide"), Path::new("api/types.md")), "../api/types.md");
        assert_eq!(relative_link(Path::new(""), Path::new("guide/install.md")), "guide/install.md");
        assert_eq!(relative_link(Path::new("guide"), Path::new("guide/usage.md")), "usage.md");
    }
}
