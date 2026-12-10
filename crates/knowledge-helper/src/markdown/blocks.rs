use super::doc::Doc;
use super::inline::{decorate, plain};
use super::links::LinkTarget;
use super::media::ImageTarget;
use super::source::LineMap;
use crate::tsp::Node;
use pulldown_cmark::{Alignment, Event, Options, Parser};
use std::ops::Range;

pub(super) enum Kind {
    Root,
    Paragraph,
    Heading(usize),
    Quote,
    Code { lang: String },
    Html,
    List { start: Option<u64>, tasks: bool },
    Item { task: Option<Task> },
    Footnote(String),
    Table,
    Head,
    Row,
    Cell,
    Inline(&'static str, &'static str),
    Link(LinkTarget),
    Image(ImageTarget),
}

#[derive(Clone, Copy)]
pub(super) struct Task {
    pub checked: bool,
    pub ordinal: Option<usize>,
}

pub(super) struct Frame {
    pub kind: Kind,
    pub nodes: Vec<Node>,
    pub text: String,
}

pub(super) struct Walker<'w, 'a> {
    pub doc: &'w mut Doc<'a>,
    pub text: &'w str,
    pub lines: &'w LineMap,
    pub stack: Vec<Frame>,
    pub aligns: Vec<Alignment>,
    nested: usize,
}

pub(super) fn render(doc: &mut Doc, text: &str, lines: &LineMap) -> Vec<Node> {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_MATH
        | Options::ENABLE_WIKILINKS;
    let mut walker = Walker {
        doc,
        text,
        lines,
        stack: vec![frame(Kind::Root)],
        aligns: Vec::new(),
        nested: 0,
    };

    for (event, range) in Parser::new_ext(text, options).into_offset_iter() {
        walker.event(event, range);
    }

    walker.flush();
    let root = walker.stack.swap_remove(0);
    root.nodes
}

fn frame(kind: Kind) -> Frame {
    Frame {
        kind,
        nodes: Vec::new(),
        text: String::new(),
    }
}

impl Walker<'_, '_> {
    fn top(&mut self) -> &mut Frame {
        let last = self.stack.len() - 1;
        &mut self.stack[last]
    }

    fn in_link(&self) -> bool {
        self.stack.iter().any(|f| matches!(f.kind, Kind::Link(_)))
    }

    fn event(&mut self, event: Event, range: Range<usize>) {
        if matches!(self.top().kind, Kind::Image(_)) {
            self.image_event(event);
            return;
        }

        match event {
            Event::Text(text) => self.top().text.push_str(&text),
            Event::Start(tag) => {
                self.flush();
                let kind = self.open(tag);
                self.stack.push(frame(kind));
            }
            Event::End(_) => self.end(),
            other => {
                self.flush();
                if let Some(node) = self.leaf(other, range) {
                    self.top().nodes.push(node);
                }
            }
        }
    }

    fn image_event(&mut self, event: Event) {
        match event {
            Event::Start(_) => self.nested += 1,
            Event::End(_) if self.nested > 0 => self.nested -= 1,
            Event::End(_) => self.end(),
            Event::Text(text) | Event::Code(text) | Event::InlineMath(text) => {
                self.top().text.push_str(&text);
            }
            _ => {}
        }
    }

    fn end(&mut self) {
        self.flush();
        if self.stack.len() < 2 {
            return;
        }
        let Some(done) = self.stack.pop() else {
            return;
        };
        if let Some(node) = self.close(done) {
            self.top().nodes.push(node);
        }
    }

    pub(super) fn flush(&mut self) {
        if matches!(self.top().kind, Kind::Code { .. } | Kind::Image(_)) {
            return;
        }
        let in_link = self.in_link();
        let top = self.top();
        if top.text.is_empty() {
            return;
        }

        let text = std::mem::take(&mut top.text);
        if in_link {
            top.nodes.push(plain(&text));
        } else {
            decorate(&text, &mut top.nodes);
        }
    }
}
