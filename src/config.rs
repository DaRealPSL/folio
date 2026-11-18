//! Configuration: an optional `folio.toml`, overridden by command-line flags.

use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::error::{Error, Result};

pub const CONFIG_FILE: &str = "folio.toml";
pub const DEFAULT_THEME: &str = "midnight";

/// The contents of a `folio.toml` file. Every key is optional.
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FileConfig {
    /// Site title shown in the header and browser tab.
    pub title: Option<String>,
    /// Meta description.
    pub description: Option<String>,
    /// Built-in theme name, or a path to a theme directory.
    pub theme: Option<String>,
    /// Output file, relative to the config file.
    pub output: Option<PathBuf>,
    /// Minify embedded CSS and JavaScript (default: true).
    pub minify: Option<bool>,
    /// Embed the client-side search index (default: true).
    pub search: Option<bool>,
    /// Deepest heading level shown in the table of contents (default: 3).
    pub toc_depth: Option<u8>,
    /// Inline local images as data URIs (default: true).
    pub embed_images: Option<bool>,
    /// Override the theme's accent colour, e.g. `"#7aa2f7"`.
    pub accent: Option<String>,
    /// Footer text.
    pub footer: Option<String>,
    /// Document language (default: "en").
    pub lang: Option<String>,
    /// Files or directories to skip, relative to the docs root.
    pub exclude: Vec<String>,
}

/// Values supplied on the command line; these win over the config file.
#[derive(Debug, Default, Clone)]
pub struct Overrides {
    pub title: Option<String>,
    pub theme: Option<String>,
    pub output: Option<PathBuf>,
    pub no_minify: bool,
    pub no_search: bool,
}

/// Fully resolved settings used by the build pipeline.
#[derive(Debug, Clone)]
pub struct Settings {
    pub title: Option<String>,
    pub description: Option<String>,
    pub theme: String,
    pub output: Option<PathBuf>,
    pub minify: bool,
    pub search: bool,
    pub toc_depth: u8,
    pub embed_images: bool,
    pub accent: Option<String>,
    pub footer: Option<String>,
    pub lang: String,
    pub exclude: Vec<String>,
    /// The config file these settings came from, if any.
    pub config_path: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            title: None,
            description: None,
            theme: DEFAULT_THEME.to_string(),
            output: None,
            minify: true,
            search: true,
            toc_depth: 3,
            embed_images: true,
            accent: None,
            footer: None,
            lang: "en".to_string(),
            exclude: Vec::new(),
            config_path: None,
        }
    }
}

impl Settings {
    /// Load settings for `input`. An explicit config path must exist; otherwise
    /// `folio.toml` is looked up next to the input, then in the working directory.
    pub fn load(input: &Path, explicit: Option<&Path>, overrides: Overrides) -> Result<Settings> {
        let config_path = match explicit {
            Some(path) => Some(path.to_path_buf()),
            None => discover(input),
        };
        let file = match &config_path {
            Some(path) => parse_file(path)?,
            None => FileConfig::default(),
        };
        Ok(Settings::resolve(file, config_path, overrides))
    }

    pub fn resolve(file: FileConfig, config_path: Option<PathBuf>, overrides: Overrides) -> Settings {
        let defaults = Settings::default();
        let config_dir = config_path.as_deref().and_then(Path::parent).map(Path::to_path_buf);
        let relative_to_config = |path: PathBuf| match &config_dir {
            Some(dir) if path.is_relative() => dir.join(path),
            _ => path,
        };
        // A theme given as a path in the config file is relative to that file.
        let file_theme = file.theme.map(|theme| {
            let looks_like_path = theme.contains('/') || theme.contains('\\') || theme.starts_with('.');
            if looks_like_path {
                relative_to_config(PathBuf::from(&theme)).to_string_lossy().into_owned()
            } else {
                theme
            }
        });
        Settings {
            title: overrides.title.or(file.title),
            description: file.description,
            theme: overrides.theme.or(file_theme).unwrap_or(defaults.theme),
            output: overrides.output.or(file.output.map(relative_to_config)),
            minify: !overrides.no_minify && file.minify.unwrap_or(defaults.minify),
            search: !overrides.no_search && file.search.unwrap_or(defaults.search),
            toc_depth: file.toc_depth.unwrap_or(defaults.toc_depth).clamp(1, 6),
            embed_images: file.embed_images.unwrap_or(defaults.embed_images),
            accent: file.accent.filter(|a| is_safe_css_value(a)),
            footer: file.footer,
            lang: file.lang.unwrap_or(defaults.lang),
            exclude: file.exclude,
            config_path,
        }
    }
}

fn discover(input: &Path) -> Option<PathBuf> {
    let beside_input = if input.is_dir() {
        Some(input.join(CONFIG_FILE))
    } else {
        input.parent().map(|dir| dir.join(CONFIG_FILE))
    };
    beside_input
        .into_iter()
        .chain(std::iter::once(PathBuf::from(CONFIG_FILE)))
        .find(|candidate| candidate.is_file())
}

fn parse_file(path: &Path) -> Result<FileConfig> {
    let text = std::fs::read_to_string(path).map_err(|e| Error::io(path, e))?;
    toml::from_str(&text).map_err(|e| Error::Config {
        path: path.to_path_buf(),
        message: e.message().to_string(),
    })
}

/// The accent colour is spliced into CSS, so only allow characters that can
/// appear in a colour value.
fn is_safe_css_value(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value.chars().all(|c| c.is_ascii_alphanumeric() || "#(),.%- /".contains(c))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_overrides_win_over_file() {
        let file: FileConfig = toml::from_str("theme = \"paper\"\nminify = true\ntitle = \"A\"").unwrap();
        let overrides = Overrides { theme: Some("nord".into()), no_minify: true, ..Default::default() };
        let settings = Settings::resolve(file, None, overrides);
        assert_eq!(settings.theme, "nord");
        assert!(!settings.minify);
        assert_eq!(settings.title.as_deref(), Some("A"));
    }

    #[test]
    fn unknown_keys_are_rejected() {
        assert!(toml::from_str::<FileConfig>("colour = 1").is_err());
    }

    #[test]
    fn unsafe_accent_is_dropped() {
        let file: FileConfig = toml::from_str("accent = \"red;}body{display:none\"").unwrap();
        assert!(Settings::resolve(file, None, Overrides::default()).accent.is_none());
    }

    #[test]
    fn output_is_relative_to_config_file() {
        let file: FileConfig = toml::from_str("output = \"out/site.html\"").unwrap();
        let settings = Settings::resolve(file, Some(PathBuf::from("docs/folio.toml")), Overrides::default());
        assert_eq!(settings.output, Some(PathBuf::from("docs/out/site.html")));
    }
}
