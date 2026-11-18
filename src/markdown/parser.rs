use comrak::{parse_document, Arena, Node, Options};

/// The Markdown dialect Folio speaks: CommonMark plus the GitHub extensions.
pub fn options() -> Options<'static> {
    let mut options = Options::default();
    options.extension.strikethrough = true;
    options.extension.table = true;
    options.extension.autolink = true;
    options.extension.tasklist = true;
    options.extension.footnotes = true;
    options.extension.alerts = true;
    // Authors own their content, so raw HTML passes through. Folio's own
    // enhancements (anchors, highlighted code) are raw HTML nodes too.
    options.render.r#unsafe = true;
    options.render.tasklist_classes = true;
    options
}

pub fn parse<'a>(arena: &'a Arena<'a>, markdown: &str, options: &Options) -> Node<'a> {
    parse_document(arena, markdown, options)
}
