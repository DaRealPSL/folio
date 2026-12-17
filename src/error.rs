use std::path::PathBuf;

use crate::diagnostics::Diagnostic;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{}: {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("{}: not valid UTF-8 (invalid byte at offset {offset}) — {hint}", path.display())]
    InvalidEncoding {
        path: PathBuf,
        offset: usize,
        hint: &'static str,
    },

    #[error("input not found: {}{hint}", path.display())]
    InputNotFound { path: PathBuf, hint: String },

    #[error("{}", no_markdown(path, *drafts))]
    NoMarkdown { path: PathBuf, drafts: usize },

    #[error("config file not found: {} — check the path passed to --config", .0.display())]
    ConfigNotFound(PathBuf),

    #[error("invalid configuration in {}: {message}", path.display())]
    Config { path: PathBuf, message: String },

    #[error("unknown theme `{name}`{} (available: {available}; run `folio themes` for details)", hint(suggestion))]
    ThemeNotFound { name: String, suggestion: Option<&'static str>, available: String },

    #[error("theme directory {} {problem}", path.display())]
    ThemeDirectory { path: PathBuf, problem: &'static str },

    #[error("output {} is an input Markdown file; writing it would overwrite your source — choose another path with --output", .0.display())]
    OutputIsInput(PathBuf),

    #[error("output {} is a directory — pass a file path such as {}", .0.display(), .0.join("index.html").display())]
    OutputIsDirectory(PathBuf),

    #[error("cannot write output {}: {} is a file, not a directory — choose another path with --output", output.display(), blocker.display())]
    OutputParentIsFile { output: PathBuf, blocker: PathBuf },

    #[error("template error: {0}")]
    Template(#[from] minijinja::Error),

    #[error("file watcher error: {0}")]
    Watch(#[from] notify::Error),

    #[error(
        "build failed in strict mode: {} — no output written{}",
        count(.0.len()),
        .0.iter().map(|d| format!("\n  {d}")).collect::<String>()
    )]
    Strict(Vec<Diagnostic>),

    #[error("no input given — try `folio README.md` or `folio build ./docs`")]
    MissingInput,
}

fn no_markdown(path: &std::path::Path, drafts: usize) -> String {
    match drafts {
        0 => format!("no Markdown files (.md, .markdown) found in {}", path.display()),
        1 => format!("nothing to build in {}: its only Markdown file is a draft (`draft: true`)", path.display()),
        n => format!("nothing to build in {}: all {n} Markdown files are drafts (`draft: true`)", path.display()),
    }
}

fn hint(name: &Option<&str>) -> String {
    name.map(|name| format!(" — did you mean `{name}`?")).unwrap_or_default()
}

fn count(n: usize) -> String {
    if n == 1 { "1 warning".to_string() } else { format!("{n} warnings") }
}

impl Error {
    pub fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Error::Io { path: path.into(), source }
    }
}
