use std::path::Path;

use crate::error::{Error, Result};

/// Write the output file, creating parent directories as needed.
///
/// The content goes to a temporary sibling first and is renamed into place, so
/// a browser reloading during a watch rebuild never sees a half-written file.
pub fn write(path: &Path, contents: &str) -> Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
    }
    let mut tmp_name = path.file_name().unwrap_or_default().to_os_string();
    tmp_name.push(".tmp");
    let tmp = path.with_file_name(tmp_name);
    // Report the path the user asked for, not the temporary file.
    std::fs::write(&tmp, contents).map_err(|e| Error::io(path, e))?;
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        Error::io(path, e)
    })
}
