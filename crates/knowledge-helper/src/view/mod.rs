use crate::app::{App, Conn, Env, Tab};
use crate::tsp::{self, Node};
use serde_json::{json, Value};

mod document;
mod footer;
mod graph;
pub mod ids;
mod overlay;
mod properties;
mod relations;
mod states;
mod toolbar;
mod tree;

pub const ROLE: &str = "knowledge.shell";

pub fn build(app: &App, env: &Env) -> Value {
    let children = match &env.vault.conn {
        Conn::Ready(_) if env.vault.first_scan() && env.vault.scan_error.is_none() => {
            states::first_scan(env)
        }
        Conn::Ready(_) => shell(app, env),
        Conn::Empty => vec![states::hero(app)],
        Conn::Opening(root) => vec![states::opening(root)],
        Conn::Connecting(path) => vec![states::connecting(path)],
        Conn::Broken { root, reason } => vec![states::broken(root.as_deref(), reason)],
    };
    let main = tsp::set(tsp::col("none", children), "role", json!(ROLE));
    json!({ "main": main, "layer": overlay::layer(app, env) })
}

fn shell(app: &App, env: &Env) -> Vec<Node> {
    let mut children = vec![toolbar::toolbar(app, env)];
    if env.vault.notes().is_empty() {
        children.push(states::empty_vault(env.vault.scan_error.as_deref()));
        children.push(footer::footer(app, env));
        return children;
    }

    if !app.wide() {
        children.push(tabs(app));
    }
    children.push(body(app, env));
    children.push(footer::footer(app, env));
    children
}

fn tabs(app: &App) -> Node {
    let active = match app.tab {
        Tab::Tree => "tree",
        Tab::Note => "note",
        Tab::Graph => "graph",
    };
    let items = json!([
        {"id": "tree", "label": [tsp::span("Tree", "")]},
        {"id": "note", "label": [tsp::span("Note", "")]},
        {"id": "graph", "label": [tsp::span("Graph", "")]},
    ]);
    tsp::node(
        "tabs",
        json!({"key": "tabs", "variant": "segmented", "items": items, "active": active}),
        Vec::new(),
    )
}

fn pane(key: &str, class: &str, children: Vec<Node>) -> Node {
    tsp::keyed(tsp::el("div", class, children), key)
}

fn body(app: &App, env: &Env) -> Node {
    let tree = || pane("tree", "kn-pane kn-tree", tree::tree(app, env));
    let entrance = if app.entrance { "kn-in-a" } else { "kn-in-b" };
    let note_class = format!("kn-pane kn-note {entrance}");
    let note = || pane("note", &note_class, document::document(app, env));
    let graph = || pane("graph", "kn-pane kn-graph", graph::graph(app, env));

    if !app.wide() {
        let active = match app.tab {
            Tab::Tree => tree(),
            Tab::Note => note(),
            Tab::Graph => graph(),
        };
        return tsp::keyed(tsp::el("div", "kn-body kn-narrow", vec![active]), "body");
    }

    let (panes, sizes, min) = if app.tree.hidden {
        (
            vec![note(), graph()],
            &app.shares.two,
            json!(["32ch", "24ch"]),
        )
    } else {
        (
            vec![tree(), note(), graph()],
            &app.shares.three,
            json!(["18ch", "32ch", "24ch"]),
        )
    };
    tsp::node(
        "split",
        json!({"key": "body", "variant": "tiles", "sizes": sizes, "min": min, "grow": 1, "role": "knowledge.body"}),
        panes,
    )
}
