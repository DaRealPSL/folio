use std::collections::HashSet;

use comrak::arena_tree::NodeEdge;
use comrak::nodes::{AstNode, NodeValue};
use comrak::{Arena, Node};

use crate::navigation::search::Section;
use crate::utils::{escape_html, paths};

#[derive(Debug, Clone, PartialEq)]
pub struct Heading {
    pub level: u8,
    /// Element id, unique within the generated file.
    pub id: String,
    pub text: String,
}

/// Give every heading a stable id and a permalink anchor, and split the
/// document's text into per-heading sections for search.
pub fn process<'a>(
    arena: &'a Arena<'a>,
    root: Node<'a>,
    page_id: Option<&str>,
) -> (Vec<Heading>, Vec<Section>) {
    let mut headings = Vec::new();
    let mut heading_nodes = Vec::new();
    let mut sections = vec![Section { id: page_id.unwrap_or("").to_string(), heading: String::new(), text: String::new() }];
    let mut slugs = Slugger::default();
    let mut inside_heading: Option<Node<'a>> = None;

    for edge in root.traverse() {
        match edge {
            NodeEdge::Start(node) => {
                if inside_heading.is_some() {
                    continue;
                }
                let ast = node.data.borrow();
                let text = &mut sections.last_mut().expect("there is always a section").text;
                match &ast.value {
                    NodeValue::Heading(heading) => {
                        let title = collect_text(node);
                        let slug = slugs.unique(&title);
                        let id = match page_id {
                            Some(page) => format!("{page}:{slug}"),
                            None => slug,
                        };
                        headings.push(Heading { level: heading.level, id: id.clone(), text: title.clone() });
                        sections.push(Section { id, heading: title, text: String::new() });
                        heading_nodes.push(node);
                        inside_heading = Some(node);
                    }
                    NodeValue::Text(literal) => text.push_str(literal),
                    NodeValue::Code(code) => text.push_str(&code.literal),
                    NodeValue::CodeBlock(block) => text.push_str(&block.literal),
                    NodeValue::SoftBreak | NodeValue::LineBreak => text.push(' '),
                    _ => {}
                }
            }
            NodeEdge::End(node) => {
                if inside_heading.is_some_and(|heading| std::ptr::eq(heading, node)) {
                    inside_heading = None;
                } else if inside_heading.is_none() && node.data.borrow().value.block() {
                    sections.last_mut().expect("there is always a section").text.push(' ');
                }
            }
        }
    }

    for (node, heading) in heading_nodes.into_iter().zip(&headings) {
        let id = escape_html(&heading.id);
        let anchor = format!(
            "<a class=\"anchor\" id=\"{id}\" href=\"#{id}\" aria-label=\"Link to this section\"></a>"
        );
        node.prepend(arena.alloc(AstNode::from(NodeValue::HtmlInline(anchor))));
    }

    for section in &mut sections {
        section.text = section.text.split_whitespace().collect::<Vec<_>>().join(" ");
    }
    sections.retain(|s| !s.heading.is_empty() || !s.text.is_empty());
    (headings, sections)
}

/// The plain text of a node: its text and inline code, without markup.
pub fn collect_text<'a>(node: Node<'a>) -> String {
    let mut text = String::new();
    for descendant in node.descendants() {
        match &descendant.data.borrow().value {
            NodeValue::Text(literal) => text.push_str(literal),
            NodeValue::Code(code) => text.push_str(&code.literal),
            NodeValue::SoftBreak | NodeValue::LineBreak => text.push(' '),
            _ => {}
        }
    }
    text.trim().to_string()
}

/// Hands out unique slugs: `usage`, `usage-1`, `usage-2`, …
#[derive(Default)]
struct Slugger {
    used: HashSet<String>,
}

impl Slugger {
    fn unique(&mut self, text: &str) -> String {
        let mut base = paths::slugify(text);
        if base.is_empty() {
            base.push_str("section");
        }
        if self.used.insert(base.clone()) {
            return base;
        }
        let mut n = 1;
        loop {
            let candidate = format!("{base}-{n}");
            if self.used.insert(candidate.clone()) {
                return candidate;
            }
            n += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs_are_unique() {
        let mut slugs = Slugger::default();
        assert_eq!(slugs.unique("Usage"), "usage");
        assert_eq!(slugs.unique("Usage"), "usage-1");
        assert_eq!(slugs.unique("Usage"), "usage-2");
        assert_eq!(slugs.unique("usage 1"), "usage-1-1");
        assert_eq!(slugs.unique("!!!"), "section");
    }
}
