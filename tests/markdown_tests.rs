//! Markdown rendering: the HTML fragment and the metadata extracted alongside it.

use folio::markdown::{render, RenderContext};

const BASIC: &str = include_str!("fixtures/basic.md");
const COMPLEX: &str = include_str!("fixtures/complex.md");

fn html(markdown: &str) -> String {
    render(markdown, &RenderContext::standalone()).html
}

#[test]
fn basic_inline_formatting() {
    let out = html(BASIC);
    assert!(out.contains("<strong>bold</strong>"));
    assert!(out.contains("<em>italic</em>"));
    assert!(out.contains("<code>inline code</code>"));
}

#[test]
fn headings_get_ids_and_anchors() {
    let doc = render(BASIC, &RenderContext::standalone());
    assert_eq!(doc.title.as_deref(), Some("Basic Document"));
    let ids: Vec<&str> = doc.headings.iter().map(|h| h.id.as_str()).collect();
    assert_eq!(ids, ["basic-document", "first-section", "second-section"]);
    assert!(doc.html.contains("<a class=\"anchor\" id=\"first-section\" href=\"#first-section\""));
}

#[test]
fn duplicate_headings_get_unique_ids() {
    let doc = render(COMPLEX, &RenderContext::standalone());
    let usage: Vec<&str> =
        doc.headings.iter().filter(|h| h.text == "Usage").map(|h| h.id.as_str()).collect();
    assert_eq!(usage, ["usage", "usage-1"]);
}

#[test]
fn headings_are_namespaced_inside_a_site() {
    let ctx = RenderContext { page_id: Some("/guide"), ..RenderContext::standalone() };
    let doc = render("# Guide\n\n## Setup\n\n[jump](#setup)\n", &ctx);
    assert_eq!(doc.headings[1].id, "/guide:setup");
    assert!(doc.html.contains("href=\"#/guide:setup\">jump</a>"));
}

#[test]
fn gfm_extensions() {
    let out = html(COMPLEX);
    assert!(out.contains("<table>"));
    assert!(out.contains("<th align=\"center\">Purpose</th>"));
    assert!(out.contains("<del>strikethrough</del>"));
    assert!(out.contains("<a href=\"https://example.org\">https://example.org</a>"));
    assert!(out.contains("class=\"footnotes\""));
    assert!(out.contains("type=\"checkbox\" class=\"task-list-item-checkbox\" checked=\"\""));
    assert!(out.contains("<blockquote>"));
}

#[test]
fn callouts() {
    let out = html(COMPLEX);
    assert!(out.contains("<div class=\"callout callout-note\">"));
    assert!(out.contains("<div class=\"callout callout-warning\">"));
    assert!(out.contains("Custom title</p>"));
    assert!(out.contains("Be careful when a &lt; b &amp; c."));
    // Callout bodies are still Markdown.
    assert!(out.contains("A note with <code>code</code> inside."));
    assert!(!out.contains("[!NOTE]"));
}

#[test]
fn code_blocks_are_highlighted() {
    let out = html(COMPLEX);
    for lang in ["rust", "python", "json", "toml"] {
        assert!(out.contains(&format!("<code class=\"language-{lang}\">")), "missing {lang}");
    }
    assert!(out.contains("hl-comment"));
    assert!(out.contains("hl-string"));
    assert!(out.contains("class=\"code-copy\""));
}

#[test]
fn unhighlighted_code_is_escaped() {
    let out = html(COMPLEX);
    assert!(out.contains("plain text &lt;not html&gt;"));
    assert!(out.contains("still &lt;escaped&gt;"));
}

#[test]
fn raw_html_passes_through() {
    let out = html(COMPLEX);
    assert!(out.contains("<details>"));
    assert!(out.contains("<strong>content</strong>"));
}

#[test]
fn sections_feed_search() {
    let doc = render(COMPLEX, &RenderContext::standalone());
    let tables = doc.sections.iter().find(|s| s.heading == "Tables").expect("a Tables section");
    assert_eq!(tables.id, "tables");
    assert!(tables.text.contains("Comrak Parsing Fast"));
    let code = doc.sections.iter().find(|s| s.heading == "Code").unwrap();
    assert!(code.text.contains("pub fn add"));
    // Heading text is not repeated in the body text.
    assert!(!tables.text.contains("Tables"));
}

#[test]
fn nested_fences_keep_the_rest_of_the_document() {
    let out = html("````markdown\n```bash\nls\n```\n````\n\n## After\n");
    assert!(out.contains("id=\"after\""));
}

#[test]
fn empty_document() {
    let doc = render("", &RenderContext::standalone());
    assert_eq!(doc.html, "");
    assert!(doc.headings.is_empty() && doc.sections.is_empty());
}

fn warnings(markdown: &str) -> Vec<(Option<usize>, String)> {
    render(markdown, &RenderContext::standalone())
        .warnings
        .into_iter()
        .map(|w| (w.line, w.message))
        .collect()
}

#[test]
fn well_formed_markdown_has_no_warnings() {
    assert_eq!(warnings(BASIC), []);
    // The fixture deliberately uses a language Folio cannot highlight.
    let found = warnings(COMPLEX);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].1.contains("`nosuchlanguage`"));
}

#[test]
fn unclosed_fence_is_reported() {
    let found = warnings("# Title\n\n```rust\nfn main() {}\n\n## Lost heading\n");
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, Some(3));
    assert!(found[0].1.contains("never closed"), "{}", found[0].1);
}

#[test]
fn unknown_code_language_is_reported() {
    let found = warnings("```nosuchlang\nx\n```\n\n```text\nplain\n```\n");
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].1.contains("`nosuchlang`"));
}

#[test]
fn unsupported_callout_type_is_reported() {
    let found = warnings("> [!NOTE]\n> fine\n\n> [!DANGER]\n> Hot.\n\n> [link] text\n");
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, Some(4));
    assert!(found[0].1.contains("`[!DANGER]`"));
}

#[test]
fn links_to_missing_headings_are_reported() {
    let markdown = "# Install Steps\n\n\
        [ok](#install-steps) [top](#top) [raw](#raw-anchor) [encoded](#install%2Dsteps)\n\n\
        <a id=\"raw-anchor\"></a>\n\n\
        [typo](#instal-steps) [gone](#changelog)\n";
    let found = warnings(markdown);
    assert_eq!(found.len(), 2, "{found:?}");
    assert_eq!(found[0].0, Some(7));
    assert_eq!(
        found[0].1,
        "broken link: `#instal-steps` — no heading `#instal-steps` on this page — did you mean `#install-steps`?"
    );
    assert_eq!(found[1].1, "broken link: `#changelog` — no heading `#changelog` on this page");
}

#[test]
fn empty_link_targets_are_reported() {
    let found = warnings("# T\n\n[nowhere]()\n");
    assert_eq!(found, [(Some(3), "link has an empty target, so it leads nowhere".to_string())]);
}
