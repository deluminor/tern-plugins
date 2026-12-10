use super::doc::Doc;
use super::inline::text_el;
use super::media;
use crate::engine::assets::{find_asset, is_image};
use crate::engine::links::{blocked_link, resolve_vault_link, LinkResolution};
use crate::engine::types::VaultLink;
use crate::tsp::{self, Node};
use pulldown_cmark::LinkType;
use serde_json::json;

pub(super) struct LinkTarget {
    pub kind: LinkType,
    pub dest: String,
}

pub(super) fn is_wiki(kind: LinkType) -> bool {
    matches!(kind, LinkType::WikiLink { .. })
}

pub(super) fn link(doc: &mut Doc, target: &LinkTarget, children: Vec<Node>, label: &str) -> Node {
    match target.kind {
        LinkType::Autolink => return external(&target.dest, "kn-link", children),
        LinkType::Email => {
            return external(&format!("mailto:{}", target.dest), "kn-link", children)
        }
        _ => {}
    }

    let link = VaultLink {
        target: target.dest.clone(),
        kind: if is_wiki(target.kind) {
            "wiki"
        } else {
            "markdown"
        }
        .into(),
    };
    match resolve_vault_link(doc.input.index, doc.input.path, &link) {
        LinkResolution::Resolved { path } => note(&path, "kn-link", children),
        LinkResolution::Missing => inert(
            "kn-link kn-missing",
            &format!("No note matches “{}”", target.dest),
            children,
        ),
        LinkResolution::Ambiguous => inert(
            "kn-link kn-missing",
            &format!(
                "Several notes match “{}”; rename one or link by path",
                target.dest
            ),
            children,
        ),
        LinkResolution::Attachment { path: None } => external(&target.dest, "kn-link", children),
        LinkResolution::Attachment { path: Some(path) } => {
            attachment(doc, &target.dest, &path, label, children)
        }
    }
}

pub(super) fn note(path: &str, class: &str, children: Vec<Node>) -> Node {
    let node = tsp::set(tsp::el("span", class, children), "title", json!(path));
    tsp::on_click(node, &format!("open={path}"))
}

pub(super) fn external(url: &str, class: &str, children: Vec<Node>) -> Node {
    if let Some(reason) = blocked_link(url) {
        return inert(&format!("{class} kn-missing"), &reason, children);
    }
    let node = tsp::el("span", &format!("{class} kn-external"), children);
    tsp::on_click(tsp::set(node, "title", json!(url)), &format!("ext={url}"))
}

fn inert(class: &str, title: &str, children: Vec<Node>) -> Node {
    tsp::set(tsp::el("span", class, children), "title", json!(title))
}

fn attachment(doc: &mut Doc, dest: &str, path: &str, label: &str, children: Vec<Node>) -> Node {
    if is_image(path) {
        if let Some(found) = find_asset(doc.input.entries, doc.input.path, dest) {
            return media::vault_image(doc, &found, None, label);
        }
    }
    let chip = tsp::el("span", "kn-chip kn-attachment", children);
    tsp::set(chip, "title", json!(format!("Attachment: {path}")))
}

pub(super) fn embed_note(doc: &mut Doc, dest: &str, label: &str) -> Node {
    let target = LinkTarget {
        kind: LinkType::WikiLink { has_pothole: false },
        dest: dest.to_string(),
    };
    let children = vec![text_el("span", "", label)];
    let node = link(doc, &target, children, label);
    let class = node["p"]["class"].as_str().unwrap_or("kn-link").to_string();
    tsp::set(node, "class", json!(format!("{class} kn-embed")))
}
