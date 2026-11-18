use serde::Serialize;

/// The text under one heading of a page.
#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    /// Element id to jump to (empty for the top of a single document).
    pub id: String,
    /// Heading text (empty for content before the first heading).
    pub heading: String,
    pub text: String,
}

/// One searchable record. Field names are short because the index is embedded in the page.
#[derive(Serialize)]
struct Record<'a> {
    /// Page title.
    p: &'a str,
    /// Section heading.
    h: &'a str,
    /// Target element id.
    id: &'a str,
    /// Section text.
    t: &'a str,
}

/// Build the JSON search index from `(page title, page id, sections)` triples.
///
/// The result is safe to embed inside a `<script>` element.
pub fn build_index(pages: &[(&str, &str, &[Section])]) -> String {
    let records: Vec<Record> = pages
        .iter()
        .flat_map(|(title, _, sections)| {
            sections.iter().map(move |section| Record {
                p: title,
                h: if section.heading.is_empty() { title } else { &section.heading },
                id: &section.id,
                t: &section.text,
            })
        })
        .collect();
    let json = serde_json::to_string(&records).expect("search records always serialize");
    // Keep `</script>` and `<!--` in document text from ending the script element.
    json.replace("</", "<\\/").replace("<!--", "<\\u0021--")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_is_script_safe() {
        let sections = [Section { id: "a".into(), heading: "A".into(), text: "x </script> y".into() }];
        let json = build_index(&[("Page", "/", &sections)]);
        assert!(!json.contains("</script>"));
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed[0]["t"], "x </script> y");
        assert_eq!(parsed[0]["p"], "Page");
    }
}
