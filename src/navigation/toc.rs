use crate::markdown::Heading;
use crate::utils::escape_html;

/// Render the "On this page" list: headings from level 2 down to `max_depth`,
/// nested by level. Returns an empty string when there is nothing worth listing.
pub fn render(headings: &[Heading], max_depth: u8) -> String {
    let entries: Vec<&Heading> =
        headings.iter().filter(|h| h.level >= 2 && h.level <= max_depth).collect();
    if entries.len() < 2 {
        return String::new();
    }

    let mut html = String::from("<ul>");
    // Levels of the currently open lists, outermost first.
    let mut open: Vec<u8> = vec![entries[0].level];
    for (i, heading) in entries.iter().enumerate() {
        if i > 0 {
            let current = *open.last().expect("a list is always open");
            if heading.level > current {
                html.push_str("<ul>");
                open.push(heading.level);
            } else {
                html.push_str("</li>");
                while open.len() > 1 && heading.level < *open.last().expect("non-empty") {
                    html.push_str("</ul></li>");
                    open.pop();
                }
            }
        }
        let id = escape_html(&heading.id);
        html.push_str(&format!("<li><a href=\"#{id}\">{}</a>", escape_html(&heading.text)));
    }
    html.push_str("</li>");
    for _ in 1..open.len() {
        html.push_str("</ul></li>");
    }
    html.push_str("</ul>");
    html
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h(level: u8, text: &str) -> Heading {
        Heading { level, id: text.to_lowercase(), text: text.to_string() }
    }

    #[test]
    fn nests_by_level() {
        let html = render(&[h(1, "Title"), h(2, "A"), h(3, "B"), h(4, "Deep"), h(2, "C")], 3);
        assert_eq!(
            html,
            "<ul><li><a href=\"#a\">A</a><ul><li><a href=\"#b\">B</a></li></ul></li><li><a href=\"#c\">C</a></li></ul>"
        );
    }

    #[test]
    fn tolerates_skipped_levels() {
        let html = render(&[h(3, "A"), h(2, "B"), h(3, "C")], 3);
        assert_eq!(html.matches("<ul>").count(), html.matches("</ul>").count());
        assert_eq!(html.matches("<li>").count(), html.matches("</li>").count());
    }

    #[test]
    fn too_few_headings_means_no_toc() {
        assert_eq!(render(&[h(1, "Title"), h(2, "Only")], 3), "");
    }
}
