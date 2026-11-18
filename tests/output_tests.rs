//! Whole-document output: single files, documentation sites, themes and settings.

use std::path::Path;

use folio::{generate, render_markdown, Settings};

const BASIC: &str = include_str!("fixtures/basic.md");
const COMPLEX: &str = include_str!("fixtures/complex.md");

fn docs() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/docs"))
}

fn site() -> String {
    generate(docs(), &Settings::default()).unwrap().html
}

/// Position of `needle`, panicking with a useful message when it is missing.
fn at(haystack: &str, needle: &str) -> usize {
    haystack.find(needle).unwrap_or_else(|| panic!("missing: {needle}"))
}

#[test]
fn single_file_is_self_contained() {
    let html = render_markdown(BASIC, &Settings::default()).unwrap();
    assert!(html.starts_with("<!DOCTYPE html>"));
    assert!(html.contains("<title>Basic Document</title>"));
    assert!(html.contains("<style>") && html.contains("<script>"));
    // Nothing is fetched at runtime.
    for external in ["rel=\"stylesheet\"", "src=\"http", "<script src", "@import", "url(http"] {
        assert!(!html.contains(external), "found external reference: {external}");
    }
    assert!(html.contains("data-mode=\"single\""));
    assert!(!html.contains("class=\"sidebar\""));
}

#[test]
fn single_file_has_toc_and_search() {
    let html = render_markdown(BASIC, &Settings::default()).unwrap();
    assert!(html.contains("<aside class=\"toc\""));
    assert!(html.contains("<li><a href=\"#first-section\">First Section</a>"));
    assert!(html.contains("id=\"folio-search-index\""));
    assert!(html.contains("\"h\":\"Second Section\""));
}

#[test]
fn front_matter_sets_title_and_description() {
    let html = render_markdown(COMPLEX, &Settings::default()).unwrap();
    assert!(html.contains("<title>Complex Fixture</title>"));
    assert!(html.contains("<meta name=\"description\" content=\"Exercises every supported Markdown feature.\">"));
    assert!(!html.contains("description: Exercises"));
}

#[test]
fn every_theme_renders() {
    for theme in folio::theme::assets::BUILTIN {
        let settings = Settings { theme: theme.name.to_string(), ..Settings::default() };
        let html = render_markdown(BASIC, &settings).unwrap();
        assert!(html.contains(&format!("data-theme=\"{}\"", theme.name)));
    }
    let midnight = render_markdown(BASIC, &Settings::default()).unwrap();
    let paper = render_markdown(BASIC, &Settings { theme: "paper".into(), ..Settings::default() }).unwrap();
    assert_ne!(midnight, paper);
}

#[test]
fn unknown_theme_is_an_error() {
    let settings = Settings { theme: "nope".into(), ..Settings::default() };
    assert!(render_markdown(BASIC, &settings).is_err());
}

#[test]
fn settings_change_the_output() {
    let defaults = render_markdown(BASIC, &Settings::default()).unwrap();

    let unminified = render_markdown(BASIC, &Settings { minify: false, ..Settings::default() }).unwrap();
    assert!(unminified.len() > defaults.len());

    let no_search = render_markdown(BASIC, &Settings { search: false, ..Settings::default() }).unwrap();
    assert!(!no_search.contains("id=\"folio-search-index\""));
    assert!(!no_search.contains("class=\"search-btn\""));

    let custom = Settings {
        title: Some("Custom <Title>".into()),
        accent: Some("#ff0066".into()),
        footer: Some("© Example".into()),
        ..Settings::default()
    };
    let html = render_markdown(BASIC, &custom).unwrap();
    assert!(html.contains("<title>Custom &lt;Title&gt;</title>"));
    assert!(html.contains(":root{--accent:#ff0066}"));
    assert!(html.contains("© Example"));
}

#[test]
fn site_contains_every_published_page() {
    let generated = generate(docs(), &Settings::default()).unwrap();
    assert!(generated.is_site);
    assert_eq!(generated.pages, 5);
    assert_eq!(generated.title, "Fixture Docs");
    let html = generated.html;
    assert!(html.contains("data-mode=\"site\""));
    for id in ["/", "/guide", "/guide/install", "/guide/usage", "/reference/config"] {
        assert!(html.contains(&format!("id=\"{id}\" data-title=")), "missing page {id}");
    }
    assert!(!html.contains("This page must not be published"));
}

#[test]
fn site_sidebar_follows_the_directory_layout() {
    let html = site();
    let sidebar = &html[at(&html, "<nav class=\"sidebar\"")..at(&html, "<main")];
    let order = [
        "<a href=\"#/\">Fixture Docs</a>",
        "<span class=\"nav-label\">Guide</span>",
        "<a href=\"#/guide\">Guide</a>",
        "<a href=\"#/guide/install\">Installation</a>",
        "<a href=\"#/guide/usage\">Using Folio</a>",
        "<span class=\"nav-label\">Reference</span>",
        "<a href=\"#/reference/config\">Configuration</a>",
    ];
    let positions: Vec<usize> = order.iter().map(|needle| at(sidebar, needle)).collect();
    assert!(positions.windows(2).all(|pair| pair[0] < pair[1]), "sidebar out of order: {sidebar}");
}

#[test]
fn site_links_are_rewritten_to_routes() {
    let html = site();
    assert!(html.contains("<a href=\"#/guide/install\">installation guide</a>"));
    assert!(html.contains("<a href=\"#/reference/config:options\">configuration options</a>"));
    assert!(html.contains("<a href=\"#/guide\">the guide</a>"));
    assert!(html.contains("<a href=\"#/guide/usage\">usage</a>"));
    assert!(html.contains("<a href=\"#/\">back home</a>"));
    assert!(html.contains("<a href=\"#/guide/install:requirements\">requirements</a>"));
    assert!(!html.contains(".md\""));
}

#[test]
fn site_pages_have_previous_and_next() {
    let html = site();
    let install = &html[at(&html, "id=\"/guide/install\"")..at(&html, "id=\"/guide/usage\"")];
    assert!(install.contains("class=\"pager-prev\" href=\"#/guide\""));
    assert!(install.contains("class=\"pager-next\" href=\"#/guide/usage\""));
}

#[test]
fn site_search_index_covers_all_pages() {
    let html = site();
    let start = at(&html, "id=\"folio-search-index\">") + "id=\"folio-search-index\">".len();
    let end = start + at(&html[start..], "</script>");
    let index: serde_json::Value = serde_json::from_str(&html[start..end]).expect("valid JSON");
    let records = index.as_array().unwrap();
    let watch = records.iter().find(|r| r["h"] == "Watch Mode").expect("a Watch Mode record");
    assert_eq!(watch["p"], "Using Folio");
    assert_eq!(watch["id"], "/guide/usage:watch-mode");
    assert!(watch["t"].as_str().unwrap().contains("quokka"));
    assert!(records.iter().all(|r| r["p"] != "Unfinished"));
}

#[test]
fn local_images_are_embedded() {
    let html = site();
    assert!(html.contains("<img src=\"data:image/svg+xml;base64,"));
    assert!(!html.contains("assets/logo.svg"));

    let linked = generate(docs(), &Settings { embed_images: false, ..Settings::default() }).unwrap().html;
    assert!(linked.contains("<img src=\"assets/logo.svg\""));
}

#[test]
fn excluded_paths_are_skipped() {
    let settings = Settings { exclude: vec!["02-reference".into()], ..Settings::default() };
    let generated = generate(docs(), &settings).unwrap();
    assert_eq!(generated.pages, 4);
    assert!(!generated.html.contains("id=\"/reference/config\""));
}

#[test]
fn missing_input_is_an_error() {
    let err = generate(Path::new("does/not/exist.md"), &Settings::default()).unwrap_err();
    assert!(err.to_string().contains("input not found"));
}
