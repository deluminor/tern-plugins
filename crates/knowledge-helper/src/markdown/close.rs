use super::blocks::{Frame, Kind, Task, Walker};
use super::inline::text_el;
use super::tags::math;
use super::{links, media};
use crate::tsp::{self, Node};
use pulldown_cmark::Alignment;
use serde_json::json;

impl Walker<'_, '_> {
    pub(super) fn close(&mut self, done: Frame) -> Option<Node> {
        let Frame {
            kind, nodes, text, ..
        } = done;
        let node = match kind {
            Kind::Root => return None,
            Kind::Paragraph => paragraph(nodes),
            Kind::Heading(level) => {
                let tag = format!("h{}", level.min(4));
                tsp::el(&tag, &format!("kn-h kn-h{level}"), nodes)
            }
            Kind::Quote => tsp::el("blockquote", "kn-quote", nodes),
            Kind::Code { lang } => code_block(&lang, &text),
            Kind::Html => tsp::el("div", "kn-html", nodes),
            Kind::List { start, tasks } => list(start, tasks, nodes),
            Kind::Item { task } => self.item(task, nodes),
            Kind::Footnote(label) => {
                let mut children = vec![text_el("span", "kn-fn-label", &format!("[{label}]"))];
                children.extend(nodes);
                tsp::el("div", "kn-footnote", children)
            }
            Kind::Table => table(nodes),
            Kind::Head => tsp::el("thead", "", vec![tsp::el("tr", "", nodes)]),
            Kind::Row => tsp::el("tr", "", nodes),
            Kind::Cell => self.cell(nodes),
            Kind::Inline(tag, class) => tsp::el(tag, class, nodes),
            Kind::Link(target) => {
                let label = nodes_label(&nodes);
                links::link(self.doc, &target, nodes, &label)
            }
            Kind::Image(target) => media::image(self.doc, &target, &text),
        };
        Some(node)
    }

    fn item(&mut self, task: Option<Task>, nodes: Vec<Node>) -> Node {
        let Some(task) = task else {
            return tsp::el("li", "kn-li", nodes);
        };

        if let Some(Frame {
            kind: Kind::List { tasks, .. },
            ..
        }) = self.stack.last_mut()
        {
            *tasks = true;
        }

        let class = if task.checked {
            "kn-li kn-task kn-done"
        } else {
            "kn-li kn-task"
        };
        let mut children = vec![checkbox(task)];
        children.extend(nodes);
        tsp::el("li", class, children)
    }

    fn cell(&self, nodes: Vec<Node>) -> Node {
        let (tag, index) = match self.stack.last() {
            Some(Frame {
                kind: Kind::Head,
                nodes: siblings,
                ..
            }) => ("th", siblings.len()),
            Some(parent) => ("td", parent.nodes.len()),
            None => ("td", 0),
        };
        let cell = tsp::el(tag, "", nodes);
        let align = match self.aligns.get(index) {
            Some(Alignment::Left) => "left",
            Some(Alignment::Center) => "center",
            Some(Alignment::Right) => "right",
            _ => return cell,
        };
        tsp::set(cell, "attrs", json!({ "data-align": align }))
    }
}

fn paragraph(mut nodes: Vec<Node>) -> Node {
    let lone_media = nodes.len() == 1 && matches!(nodes[0]["k"].as_str(), Some("image" | "math"));
    if lone_media {
        return nodes.remove(0);
    }
    tsp::el("p", "kn-p", nodes)
}

fn nodes_label(nodes: &[Node]) -> String {
    let mut out = String::new();
    for node in nodes {
        if let Some(text) = node["p"]["text"].as_str() {
            out.push_str(text);
        }
        if let Some(children) = node["c"].as_array() {
            out.push_str(&nodes_label(children));
        }
    }
    out
}

fn checkbox(task: Task) -> Node {
    let mut props = json!({
        "tag": "input",
        "type": "checkbox",
        "class": "kn-check",
        "checked": task.checked,
    });
    match task.ordinal {
        Some(ordinal) => {
            props["name"] = json!("task");
            props["value"] = json!(ordinal.to_string());
            props["key"] = json!(format!("task{ordinal}"));
        }
        None => {
            props["disabled"] = json!(true);
            props["title"] = json!("This checkbox cannot be toggled from the preview");
        }
    }
    tsp::node("el", props, Vec::new())
}

fn list(start: Option<u64>, tasks: bool, nodes: Vec<Node>) -> Node {
    let tag = if start.is_some() { "ol" } else { "ul" };
    let class = if tasks { "kn-list kn-tasks" } else { "kn-list" };
    let node = tsp::el(tag, class, nodes);
    match start {
        Some(first) if first != 1 => {
            tsp::set(node, "attrs", json!({ "data-start": first.to_string() }))
        }
        _ => node,
    }
}

fn table(mut nodes: Vec<Node>) -> Node {
    let head_at = nodes
        .iter()
        .position(|node| node["p"]["tag"].as_str() == Some("thead"));
    let mut children = Vec::new();
    if let Some(at) = head_at {
        children.push(nodes.remove(at));
    }
    children.push(tsp::el("tbody", "", nodes));
    tsp::el("table", "kn-table", children)
}

fn code_block(lang: &str, code: &str) -> Node {
    match lang {
        "mermaid" => {
            let ticks = longest_run(code, '`').max(2) + 1;
            let fence = "`".repeat(ticks);
            let source = format!("{fence}mermaid\n{code}{fence}");
            tsp::node("md", json!({ "text": source }), Vec::new())
        }
        "math" | "latex" | "tex" => math(code, true),
        _ => {
            let mut props = json!({ "text": code.strip_suffix('\n').unwrap_or(code) });
            if !lang.is_empty() {
                props["lang"] = json!(lang);
            }
            tsp::node("code", props, Vec::new())
        }
    }
}

fn longest_run(text: &str, marker: char) -> usize {
    let mut longest = 0;
    let mut run = 0;
    for character in text.chars() {
        run = if character == marker { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    longest
}
