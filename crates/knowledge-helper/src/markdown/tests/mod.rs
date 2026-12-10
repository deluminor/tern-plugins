use super::*;
use crate::engine::links::note_index;
use crate::engine::types::{VaultEntry, VaultNote};
use crate::tsp::Node;
use serde_json::Value;
use std::collections::BTreeSet;

mod blocks;
mod callouts;
mod links;
mod media;
mod tasks;

pub(super) struct Vault {
    notes: Vec<VaultNote>,
    entries: Vec<VaultEntry>,
}

pub(super) fn vault(paths: &[&str]) -> Vault {
    let notes = paths
        .iter()
        .filter(|path| path.ends_with(".md"))
        .map(|path| VaultNote {
            path: path.to_string(),
            title: path.to_string(),
            aliases: Vec::new(),
            tags: Vec::new(),
            links: Vec::new(),
        })
        .collect();
    let entries = paths
        .iter()
        .map(|path| VaultEntry {
            path: path.to_string(),
            name: path.rsplit('/').next().unwrap_or(path).to_string(),
            is_dir: false,
            is_markdown: path.ends_with(".md"),
        })
        .collect();
    Vault { notes, entries }
}

impl Vault {
    pub(super) fn render(&self, path: &str, body: &str) -> Rendered {
        self.render_with(path, body, &BTreeSet::new(), &|_| Blob::Loading)
    }

    pub(super) fn render_with(
        &self,
        path: &str,
        body: &str,
        toggled: &BTreeSet<usize>,
        blobs: &dyn Fn(&str) -> Blob,
    ) -> Rendered {
        let index = note_index(&self.notes);
        let input = DocInput {
            path,
            body,
            index: &index,
            entries: &self.entries,
            toggled_callouts: toggled,
        };
        render(&input, blobs)
    }
}

pub(super) fn all(nodes: &[Node]) -> Vec<&Node> {
    let mut out = Vec::new();
    for node in nodes {
        out.push(node);
        if let Some(children) = node["c"].as_array() {
            out.extend(all(children));
        }
    }
    out
}

pub(super) fn with_class<'a>(nodes: &'a [Node], class: &str) -> Vec<&'a Node> {
    all(nodes)
        .into_iter()
        .filter(|node| {
            node["p"]["class"]
                .as_str()
                .is_some_and(|classes| classes.split(' ').any(|c| c == class))
        })
        .collect()
}

pub(super) fn of_kind<'a>(nodes: &'a [Node], kind: &str) -> Vec<&'a Node> {
    all(nodes)
        .into_iter()
        .filter(|node| node["k"] == kind)
        .collect()
}

pub(super) fn click(node: &Node) -> Option<&str> {
    node["p"]["actions"]["click"].as_str()
}

pub(super) fn clicks(nodes: &[Node]) -> Vec<String> {
    all(nodes)
        .into_iter()
        .filter_map(click)
        .map(str::to_string)
        .collect()
}

pub(super) fn text(node: &Node) -> String {
    let mut out = node["p"]["text"].as_str().unwrap_or("").to_string();
    if let Some(children) = node["c"].as_array() {
        for child in children {
            out.push_str(&text(child));
        }
    }
    out
}

pub(super) fn prop<'a>(node: &'a Node, key: &str) -> &'a Value {
    &node["p"][key]
}
