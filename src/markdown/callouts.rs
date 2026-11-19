//! GitHub-style callouts: `> [!NOTE]`, `> [!TIP]`, `> [!IMPORTANT]`, `> [!WARNING]`, `> [!CAUTION]`.

use comrak::nodes::{AlertType, AstNode, NodeHtmlBlock, NodeValue};
use comrak::{Arena, Node};

use super::headings::collect_text;
use crate::diagnostics::Warning;
use crate::utils::escape_html;

const SUPPORTED: &str = "NOTE, TIP, IMPORTANT, WARNING, CAUTION";

struct Kind {
    class: &'static str,
    title: &'static str,
    /// Inner markup of a 24×24 stroked icon.
    icon: &'static str,
}

fn kind(alert: &AlertType) -> Kind {
    match alert {
        AlertType::Note => Kind {
            class: "note",
            title: "Note",
            icon: "<circle cx=\"12\" cy=\"12\" r=\"9\"/><path d=\"M12 11v5\"/><path d=\"M12 8h.01\"/>",
        },
        AlertType::Tip => Kind {
            class: "tip",
            title: "Tip",
            icon: "<path d=\"M9 18h6\"/><path d=\"M10 21h4\"/><path d=\"M12 3a6 6 0 0 0-4 10.5c.7.7 1 1.5 1 2.5h6c0-1 .3-1.8 1-2.5A6 6 0 0 0 12 3z\"/>",
        },
        AlertType::Important => Kind {
            class: "important",
            title: "Important",
            icon: "<path d=\"M4 5h16v11H9l-5 4z\"/><path d=\"M12 8v3\"/><path d=\"M12 13.5h.01\"/>",
        },
        AlertType::Warning => Kind {
            class: "warning",
            title: "Warning",
            icon: "<path d=\"M12 4 2.5 20h19z\"/><path d=\"M12 10v4\"/><path d=\"M12 17h.01\"/>",
        },
        AlertType::Caution => Kind {
            class: "caution",
            title: "Caution",
            icon: "<path d=\"M8 3h8l5 5v8l-5 5H8l-5-5V8z\"/><path d=\"M12 8v5\"/><path d=\"M12 16h.01\"/>",
        },
    }
}

/// Replace alert nodes with Folio's callout markup, keeping their content as Markdown.
/// Blockquotes that look like a callout of an unknown type are reported.
pub fn process<'a>(arena: &'a Arena<'a>, root: Node<'a>, warnings: &mut Vec<Warning>) {
    for node in root.descendants() {
        if !matches!(node.data.borrow().value, NodeValue::BlockQuote) {
            continue;
        }
        let Some(first) = node.first_child().filter(|c| matches!(c.data.borrow().value, NodeValue::Paragraph)) else {
            continue;
        };
        if let Some(marker) = unknown_marker(&collect_text(first)) {
            warnings.push(Warning::at(
                node.data.borrow().sourcepos.start.line,
                format!("unsupported callout type `[!{marker}]` (supported: {SUPPORTED}); rendered as a blockquote"),
            ));
        }
    }

    let alerts: Vec<Node<'a>> = root
        .descendants()
        .filter(|node| matches!(node.data.borrow().value, NodeValue::Alert(_)))
        .collect();

    for node in alerts {
        let (kind, custom_title) = match &node.data.borrow().value {
            NodeValue::Alert(alert) => (kind(&alert.alert_type), alert.title.clone()),
            _ => continue,
        };
        let title = custom_title.as_deref().filter(|t| !t.trim().is_empty()).unwrap_or(kind.title);
        let open = format!(
            "<div class=\"callout callout-{class}\"><p class=\"callout-title\"><svg viewBox=\"0 0 24 24\" width=\"18\" height=\"18\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.8\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\">{icon}</svg>{title}</p>\n",
            class = kind.class,
            icon = kind.icon,
            title = escape_html(title),
        );

        node.insert_before(html_block(arena, open));
        let children: Vec<Node<'a>> = node.children().collect();
        for child in children {
            child.detach();
            node.insert_before(child);
        }
        node.insert_before(html_block(arena, "</div>\n".to_string()));
        node.detach();
    }
}

/// `[!DANGER] …` → `DANGER`.
fn unknown_marker(text: &str) -> Option<&str> {
    let rest = text.strip_prefix("[!")?;
    let (marker, _) = rest.split_once(']')?;
    (!marker.is_empty() && marker.chars().all(|c| c.is_ascii_alphabetic())).then_some(marker)
}

fn html_block<'a>(arena: &'a Arena<'a>, literal: String) -> Node<'a> {
    arena.alloc(AstNode::from(NodeValue::HtmlBlock(NodeHtmlBlock { block_type: 6, literal })))
}
