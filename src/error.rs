use std::path::PathBuf;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{}: {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("input not found: {}", .0.display())]
    InputNotFound(PathBuf),

    #[error("no Markdown files found in {}", .0.display())]
    NoMarkdown(PathBuf),

    #[error("invalid configuration in {}: {message}", path.display())]
    Config { path: PathBuf, message: String },

    #[error("unknown theme `{name}` (available: {available})")]
    ThemeNotFound { name: String, available: String },

    #[error("template error: {0}")]
    Template(#[from] minijinja::Error),

    #[error("file watcher error: {0}")]
    Watch(#[from] notify::Error),

    #[error("no input given — try `folio README.md` or `folio build ./docs`")]
    MissingInput,
}

impl Error {
    pub fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Error::Io { path: path.into(), source }
    }
}
