use std::path::Path;

use super::assets::{self, BASE_CSS, BASE_JS};
use super::Theme;
use crate::error::{Error, Result};

/// Load a theme by built-in name, or from a directory containing `theme.css`
/// (and optionally `theme.js`). Either way it is layered on top of the base assets.
pub fn load(name: &str) -> Result<Theme> {
    if let Some(builtin) = assets::find(name) {
        return Ok(layer(builtin.name, builtin.css, builtin.js));
    }

    let dir = Path::new(name);
    let css_path = dir.join("theme.css");
    if css_path.is_file() {
        let css = std::fs::read_to_string(&css_path).map_err(|e| Error::io(&css_path, e))?;
        let js_path = dir.join("theme.js");
        let js = if js_path.is_file() {
            std::fs::read_to_string(&js_path).map_err(|e| Error::io(&js_path, e))?
        } else {
            String::new()
        };
        let theme_name = dir
            .canonicalize()
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_else(|| "custom".to_string());
        return Ok(layer(&theme_name, &css, &js));
    }

    Err(Error::ThemeNotFound {
        name: name.to_string(),
        available: assets::BUILTIN.iter().map(|t| t.name).collect::<Vec<_>>().join(", "),
    })
}

fn layer(name: &str, css: &str, js: &str) -> Theme {
    Theme {
        name: name.to_string(),
        css: format!("{BASE_CSS}\n{css}"),
        js: format!("{BASE_JS}\n{js}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_builtin_theme_loads() {
        for builtin in assets::BUILTIN {
            let theme = load(builtin.name).unwrap();
            assert!(theme.css.contains("--accent"), "{} defines an accent", builtin.name);
        }
    }

    #[test]
    fn unknown_theme_lists_alternatives() {
        let message = load("no-such-theme").unwrap_err().to_string();
        assert!(message.contains("midnight") && message.contains("paper"));
    }
}
