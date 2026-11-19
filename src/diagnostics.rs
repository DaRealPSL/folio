//! Non-fatal problems found in a document.
//!
//! Folio renders Markdown it does not fully understand as best it can rather
//! than failing the build. Each such fallback is recorded as a [`Warning`] so
//! the author learns why the output may not look as intended.

use std::fmt;
use std::path::PathBuf;

/// A problem in a Markdown document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Warning {
    /// 1-based line in the source file, when the problem has a location.
    pub line: Option<usize>,
    pub message: String,
}

impl Warning {
    pub fn new(message: impl Into<String>) -> Self {
        Warning { line: None, message: message.into() }
    }

    /// A warning at `line`. Line 0 means "no position" (e.g. nodes Folio inserted itself).
    pub fn at(line: usize, message: impl Into<String>) -> Self {
        Warning { line: (line > 0).then_some(line), message: message.into() }
    }

    /// Move the warning down by `lines`, for text that started below the top of its file.
    pub fn offset(mut self, lines: usize) -> Self {
        self.line = self.line.map(|line| line + lines);
        self
    }
}

/// A warning tied to the file it was found in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub path: PathBuf,
    pub warning: Warning,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.path.display())?;
        if let Some(line) = self.warning.line {
            write!(f, ":{line}")?;
        }
        write!(f, ": {}", self.warning.message)
    }
}
