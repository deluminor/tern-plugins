use crate::app::{App, Env};
use crate::engine::{note_index, resolve_vault_link, LinkResolution};
use crate::tsp::{self, Node};
use serde_json::json;
use std::collections::BTreeSet;

const MAX_CHIPS: usize = 40;

struct Link {
    label: String,
    path: Option<String>,
}

fn outgoing(env: &Env, path: &str) -> Vec<Link> {
    let notes = env.vault.notes();
    let Some(note) = notes.iter().find(|note| note.path == path) else {
        return Vec::new();
    };
    let index = note_index(notes);
    let mut seen = BTreeSet::new();
    note.links
        .iter()
        .filter_map(|link| match resolve_vault_link(&index, path, link) {
            LinkResolution::Resolved { path: target } if target != path => {
                seen.insert(target.clone()).then(|| Link {
                    label: title(env, &target),
                    path: Some(target),
                })
            }
            LinkResolution::Missing | LinkResolution::Ambiguous => {
                seen.insert(format!("\u{0}{}", link.target)).then(|| Link {
                    label: link.target.clone(),
                    path: None,
                })
            }
            _ => None,
        })
        .collect()
}

fn title(env: &Env, path: &str) -> String {
    env.vault
        .notes()
        .iter()
        .find(|note| note.path == path)
        .map_or_else(|| path.to_string(), |note| note.title.clone())
}

fn chip(index: usize, link: &Link) -> Node {
    let node = match &link.path {
        Some(path) => tsp::node(
            "badge",
            json!({"key": format!("l{index}"), "text": link.label, "tone": "accent", "title": path, "actions": {"click": format!("open={path}")}}),
            Vec::new(),
        ),
        None => tsp::node(
            "badge",
            json!({"key": format!("l{index}"), "text": link.label, "tone": "muted", "title": "Unresolved link"}),
            Vec::new(),
        ),
    };
    node
}

fn section(key: &str, label: &str, links: &[Link]) -> Node {
    let mut chips: Vec<Node> = links
        .iter()
        .take(MAX_CHIPS)
        .enumerate()
        .map(|(i, link)| chip(i, link))
        .collect();
    if links.len() > MAX_CHIPS {
        chips.push(tsp::plain(
            &format!("+{} more", links.len() - MAX_CHIPS),
            "muted",
        ));
    }
    if chips.is_empty() {
        chips.push(tsp::plain("None", "dim"));
    }
    tsp::keyed(
        tsp::el(
            "div",
            "kn-rel-section",
            vec![
                tsp::el("span", "kn-rel-label", vec![tsp::plain(label, "muted")]),
                tsp::el("div", "kn-rel-chips", chips),
            ],
        ),
        key,
    )
}

pub fn relations(app: &App, env: &Env, path: &str) -> Node {
    let links = outgoing(env, path);
    let incoming: Vec<Link> = app
        .backlinks
        .iter()
        .map(|(path, title)| Link {
            label: title.clone(),
            path: Some(path.clone()),
        })
        .collect();

    let summary = format!(
        "{} {} · {} {}",
        links.len(),
        if links.len() == 1 { "link" } else { "links" },
        incoming.len(),
        if incoming.len() == 1 {
            "backlink"
        } else {
            "backlinks"
        },
    );
    let toggle = tsp::node(
        "button",
        json!({
            "text": summary,
            "icon": if app.relations_open { "chev-up" } else { "chev" },
            "variant": "quiet",
            "size": "sm",
            "on": app.relations_open,
            "aria": "Links and backlinks",
            "actions": {"click": "kn.relations"},
        }),
        Vec::new(),
    );

    let mut children = vec![toggle];
    if app.relations_open {
        children.push(section("out", "Links", &links));
        children.push(section("in", "Backlinks", &incoming));
    }
    tsp::keyed(tsp::el("div", "kn-relations", children), "rel")
}
