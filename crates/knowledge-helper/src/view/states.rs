use crate::app::field::Field;
use crate::app::{App, Env};
use crate::tsp::{self, Node};
use serde_json::{json, Value};

fn body(children: Vec<Node>) -> Node {
    tsp::keyed(tsp::el("div", "kn-body kn-state", children), "body")
}

fn button(text: &str, variant: &str, action: &str) -> Node {
    tsp::node(
        "button",
        json!({"text": text, "variant": variant, "actions": {"click": action}}),
        Vec::new(),
    )
}

fn empty(key: &str, props: Value, actions: Vec<Node>) -> Node {
    tsp::keyed(tsp::node("empty", props, actions), key)
}

pub fn root_input(field: &Field) -> Node {
    tsp::node(
        "input",
        json!({
            "key": "root",
            "text": field.text,
            "cursor": field.cursor,
            "anchor": field.anchor,
            "placeholder": "~/Notes or /absolute/path/to/vault",
            "icon": "folder",
            "mono": true,
            "grow": 1,
            "aria": "Vault folder path",
        }),
        Vec::new(),
    )
}

pub fn connect_form(field: &Field, error: Option<&str>, choosing: bool) -> Vec<Node> {
    let choose = tsp::node(
        "button",
        json!({"text": "Choose…", "icon": "folder-open", "busy": choosing, "actions": {"click": "kn.choose"}}),
        Vec::new(),
    );
    let mut children = vec![
        root_input(field),
        button("Connect", "primary", "kn.connect"),
        choose,
    ];
    if let Some(error) = error {
        children.push(tsp::keyed(tsp::plain(error, "error"), "error"));
    }
    children
}

pub fn hero(app: &App) -> Node {
    let intro = empty(
        "intro",
        json!({
            "icon": "brain",
            "title": "Connect your knowledge vault",
            "text": "Choose an Obsidian or Markdown folder. Its notes and links are indexed locally and mapped as a 3D graph.",
        }),
        Vec::new(),
    );
    let form = connect_form(&app.hero, app.hero_error.as_deref(), app.choosing);
    let hero = tsp::keyed(
        tsp::el("div", "kn-hero", [vec![intro], form].concat()),
        "hero",
    );
    body(vec![hero])
}

fn waiting(key: &str, title: &str, text: &str) -> Node {
    let spinner = tsp::node(
        "spinner",
        json!({"style": "dots", "tone": "accent", "label": [tsp::span(title, "")]}),
        Vec::new(),
    );
    let line = tsp::plain(text, "muted path");
    body(vec![tsp::keyed(
        tsp::el("div", "kn-waiting", vec![spinner, line]),
        key,
    )])
}

pub fn opening(root: &str) -> Node {
    waiting("opening", "Opening your vault…", root)
}

pub fn connecting(path: &str) -> Node {
    waiting(
        "connecting",
        "Checking the folder before the first scan",
        path,
    )
}

pub fn broken(root: Option<&str>, reason: &str) -> Node {
    let mut actions = vec![button("Choose another folder", "primary", "kn.switch")];
    if root.is_some() {
        actions.push(button("Try again", "default", "kn.retry"));
    }
    actions.push(button("Disconnect", "quiet", "kn.disconnect"));
    body(vec![empty(
        "broken",
        json!({"tone": "error", "title": "The vault needs attention", "text": reason}),
        actions,
    )])
}

pub fn first_scan(env: &Env) -> Vec<Node> {
    let name = env
        .vault
        .connection()
        .map_or_else(String::new, |connection| connection.name.clone());
    let skeleton = tsp::node(
        "skeleton",
        json!({"key": "rows", "shape": "rows", "rows": 8}),
        Vec::new(),
    );
    let status = tsp::text(vec![
        tsp::span("Scanning ", "muted"),
        tsp::span(&name, "strong"),
        tsp::span(" · ", "muted"),
        tsp::span(&env.vault.progress.to_string(), "mono"),
        tsp::span(" notes indexed", "muted"),
    ]);
    vec![body(vec![tsp::keyed(
        tsp::el("div", "kn-scan", vec![status, skeleton]),
        "scan",
    )])]
}

pub fn empty_vault(error: Option<&str>) -> Node {
    let props = match error {
        Some(error) => json!({"tone": "error", "title": "The scan failed", "text": error}),
        None => json!({
            "icon": "inbox",
            "title": "This vault has no Markdown notes yet.",
            "text": "Add .md files to the folder, then rescan.",
        }),
    };
    body(vec![empty(
        "empty",
        props,
        vec![button("Rescan", "default", "kn.rescan")],
    )])
}
