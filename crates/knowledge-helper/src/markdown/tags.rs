use super::blocks::{Frame, Kind, Task, Walker};
use super::inline::{line_break, text_el};
use super::links::{is_wiki, LinkTarget};
use super::media::ImageTarget;
use super::source::bracket;
use crate::tsp::{self, Node};
use pulldown_cmark::{CodeBlockKind, Event, Tag};
use serde_json::json;
use std::ops::Range;

impl Walker<'_, '_> {
    pub(super) fn open(&mut self, tag: Tag) -> Kind {
        match tag {
            Tag::Paragraph => Kind::Paragraph,
            Tag::Heading { level, .. } => Kind::Heading(level as usize),
            Tag::BlockQuote(_) => Kind::Quote,
            Tag::CodeBlock(CodeBlockKind::Fenced(info)) => Kind::Code {
                lang: info.split_whitespace().next().unwrap_or("").to_lowercase(),
            },
            Tag::CodeBlock(CodeBlockKind::Indented) => Kind::Code {
                lang: String::new(),
            },
            Tag::HtmlBlock => Kind::Html,
            Tag::List(start) => Kind::List {
                start,
                tasks: false,
            },
            Tag::Item => Kind::Item { task: None },
            Tag::FootnoteDefinition(label) => Kind::Footnote(label.to_string()),
            Tag::Table(aligns) => {
                self.aligns = aligns;
                Kind::Table
            }
            Tag::TableHead => Kind::Head,
            Tag::TableRow => Kind::Row,
            Tag::TableCell => Kind::Cell,
            Tag::Emphasis => Kind::Inline("em", "kn-em"),
            Tag::Strong => Kind::Inline("strong", "kn-strong"),
            Tag::Strikethrough => Kind::Inline("del", "kn-del"),
            Tag::Link {
                link_type,
                dest_url,
                ..
            } => Kind::Link(LinkTarget {
                kind: link_type,
                dest: dest_url.to_string(),
            }),
            Tag::Image {
                link_type,
                dest_url,
                ..
            } => Kind::Image(ImageTarget {
                wiki: is_wiki(link_type),
                dest: dest_url.to_string(),
            }),
            _ => Kind::Inline("span", ""),
        }
    }

    pub(super) fn leaf(&mut self, event: Event, range: Range<usize>) -> Option<Node> {
        match event {
            Event::Code(code) => Some(text_el("code", "kn-code", &code)),
            Event::InlineMath(tex) => Some(math(&tex, false)),
            Event::DisplayMath(tex) => Some(math(&tex, true)),
            Event::Html(html) | Event::InlineHtml(html) => Some(text_el("span", "kn-html", &html)),
            Event::FootnoteReference(label) => {
                Some(text_el("span", "kn-fnref", &format!("[{label}]")))
            }
            Event::SoftBreak | Event::HardBreak => Some(line_break()),
            Event::Rule => Some(tsp::el("hr", "kn-hr", Vec::new())),
            Event::TaskListMarker(checked) => {
                self.mark_task(checked, &range);
                None
            }
            _ => None,
        }
    }

    fn mark_task(&mut self, checked: bool, range: &Range<usize>) {
        let ordinal = bracket(&self.text[range.clone()], range.start)
            .map(|local| self.lines.source(local))
            .and_then(|source| self.doc.ordinal(source));
        let item = self
            .stack
            .iter_mut()
            .rev()
            .find(|f| matches!(f.kind, Kind::Item { .. }));
        if let Some(Frame {
            kind: Kind::Item { task },
            ..
        }) = item
        {
            *task = Some(Task { checked, ordinal });
        }
    }
}

pub(super) fn math(tex: &str, display: bool) -> Node {
    let mut props = json!({ "text": tex.trim() });
    if display {
        props["display"] = json!(true);
    }
    tsp::node("math", props, Vec::new())
}
