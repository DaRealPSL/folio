use std::path::{Path, PathBuf};

use walkdir::{DirEntry, WalkDir};

use crate::error::{Error, Result};

const SKIPPED_DIRS: &[&str] = &["node_modules", "target"];

pub fn is_markdown(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("markdown"))
}

/// Find every Markdown file under `root`, as sorted paths relative to it.
/// Hidden entries, build directories and anything matching `exclude` are skipped.
pub fn discover(root: &Path, exclude: &[String]) -> Result<Vec<PathBuf>> {
    let keep = |entry: &DirEntry| {
        if entry.depth() == 0 {
            return true;
        }
        let name = entry.file_name().to_string_lossy();
        if name.starts_with('.') || (entry.file_type().is_dir() && SKIPPED_DIRS.contains(&&*name)) {
            return false;
        }
        let rel = entry.path().strip_prefix(root).unwrap_or(entry.path());
        !exclude.iter().any(|pattern| is_excluded(rel, pattern))
    };

    let mut files = Vec::new();
    for entry in WalkDir::new(root).follow_links(true).into_iter().filter_entry(keep) {
        let entry = entry.map_err(|e| {
            let path = e.path().unwrap_or(root).to_path_buf();
            // walkdir's own message repeats the path; keep only the OS error.
            let source = match e.io_error() {
                Some(io) => std::io::Error::new(io.kind(), io.to_string()),
                None => std::io::Error::other("symbolic link loop"),
            };
            Error::io(path, source)
        })?;
        if entry.file_type().is_file() && is_markdown(entry.path()) {
            files.push(entry.path().strip_prefix(root).unwrap_or(entry.path()).to_path_buf());
        }
    }
    files.sort();
    Ok(files)
}

/// An exclude pattern matches a relative path exactly, as a leading directory,
/// or — when it has no separator — as any single path component.
fn is_excluded(rel: &Path, pattern: &str) -> bool {
    let pattern = pattern.trim_start_matches("./").trim_end_matches('/');
    if pattern.is_empty() {
        return false;
    }
    if rel.starts_with(pattern) {
        return true;
    }
    !pattern.contains('/') && rel.components().any(|c| c.as_os_str() == pattern)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exclude_patterns() {
        assert!(is_excluded(Path::new("drafts/a.md"), "drafts"));
        assert!(is_excluded(Path::new("guide/drafts/a.md"), "drafts"));
        assert!(is_excluded(Path::new("guide/old.md"), "guide/old.md"));
        assert!(!is_excluded(Path::new("guide/new.md"), "guide/old.md"));
        assert!(!is_excluded(Path::new("drafts-final/a.md"), "drafts"));
    }
}
