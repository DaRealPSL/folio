//! Themes: a shared base stylesheet and script, layered with per-theme styles.

pub mod assets;
pub mod loader;

/// A theme ready to be embedded: the base assets with the theme's own appended.
#[derive(Debug, Clone)]
pub struct Theme {
    pub name: String,
    pub css: String,
    pub js: String,
}
