use super::doc::Doc;
use super::source::LineMap;
use crate::tsp::{self, Node};
use serde_json::json;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct CalloutHead {
    pub kind: String,
    pub title: String,
    pub fold: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Family {
    pub name: &'static str,
    pub hue: Option<u16>,
    pub icon: &'static str,
    pub tone: &'static str,
}

pub(super) fn head(line: &str) -> Option<CalloutHead> {
    let rest = line
        .trim_start()
        .strip_prefix('>')?
        .trim_start()
        .strip_prefix("[!")?;
    let (kind, after) = rest.split_once(']')?;
    if kind.is_empty()
        || !kind
            .chars()
            .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
    {
        return None;
    }

    let fold = match after.chars().next() {
        Some('-') => Some(true),
        Some('+') => Some(false),
        _ => None,
    };
    let kind = kind.to_lowercase();
    let title = after.trim_start_matches(['+', '-']).trim();
    let title = if title.is_empty() {
        capitalised(&kind)
    } else {
        title.to_string()
    };
    Some(CalloutHead { kind, title, fold })
}

fn capitalised(kind: &str) -> String {
    let mut chars = kind.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

pub(super) fn family(kind: &str) -> Family {
    let (name, hue, icon, tone) = match kind {
        "tip" | "hint" | "important" | "success" | "check" | "done" => {
            ("success", Some(144), "check", "success")
        }
        "warning" | "caution" | "attention" => ("warning", Some(36), "warn", "warning"),
        "danger" | "error" | "bug" | "failure" | "fail" | "missing" => {
            ("danger", Some(0), "shield-alert", "error")
        }
        "question" | "help" | "faq" => ("question", Some(274), "message", "accent"),
        "example" => ("example", Some(295), "list", "accent"),
        "abstract" | "summary" | "tldr" => ("abstract", Some(173), "sparkle", "info"),
        "quote" | "cite" => ("quote", None, "note", "muted"),
        _ => ("note", Some(209), "note", "info"),
    };
    Family {
        name,
        hue,
        icon,
        tone,
    }
}

pub(super) fn render(doc: &mut Doc, head: &CalloutHead, body: &str, lines: &LineMap) -> Node {
    let index = doc.next_callout();
    let content = doc.render_text(body, lines);
    let folded = head.fold.is_some_and(|folded| folded != doc.toggled(index));
    let family = family(&head.kind);

    let mut class = format!("kn-callout kn-co-{}", family.name);
    if folded {
        class.push_str(" kn-folded");
    }
    let mut attrs = json!({ "data-kind": head.kind, "data-family": family.name });
    if let Some(hue) = family.hue {
        attrs["data-hue"] = json!(hue.to_string());
    }

    let mut children = vec![header(head, family, index, folded)];
    if !folded {
        children.push(tsp::el("div", "kn-callout-body", content));
    }
    let node = tsp::el("div", &class, children);
    tsp::keyed(tsp::set(node, "attrs", attrs), &format!("co{index}"))
}

fn header(head: &CalloutHead, family: Family, index: usize, folded: bool) -> Node {
    let icon = tsp::node(
        "icon",
        json!({ "name": family.icon, "tone": family.tone }),
        Vec::new(),
    );
    let title = tsp::set(
        tsp::el("span", "kn-callout-title", Vec::new()),
        "text",
        json!(head.title),
    );
    let mut children = vec![icon, title];

    if head.fold.is_none() {
        return tsp::el("div", "kn-callout-head", children);
    }

    let chevron = if folded { "chev-r" } else { "chev" };
    children.push(tsp::node(
        "icon",
        json!({ "name": chevron, "role": "chevron" }),
        Vec::new(),
    ));
    let node = tsp::el("div", "kn-callout-head kn-foldable", children);
    let node = tsp::set(
        node,
        "attrs",
        json!({ "role": "button", "aria-expanded": (!folded).to_string() }),
    );
    let node = tsp::set(
        node,
        "title",
        json!(if folded { "Expand" } else { "Collapse" }),
    );
    tsp::on_click(node, &format!("callout={index}"))
}
