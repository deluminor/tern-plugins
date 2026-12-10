use crate::app::{App, Env, Region};
use crate::tsp::{self, Node};
use serde_json::json;

pub fn icon_button(icon: &str, title: &str, action: &str) -> Node {
    tsp::node(
        "button",
        json!({"icon": icon, "title": title, "aria": title, "variant": "quiet", "size": "sm", "actions": {"click": action}}),
        Vec::new(),
    )
}

pub fn labeled(icon: &str, text: &str, action: &str) -> Node {
    tsp::node(
        "button",
        json!({"icon": icon, "text": text, "variant": "quiet", "size": "sm", "actions": {"click": action}}),
        Vec::new(),
    )
}

pub fn search(app: &App) -> Node {
    let focused = app.focus == Region::Search;
    tsp::node(
        "input",
        json!({
            "key": "search",
            "text": app.search.text,
            "cursor": app.search.cursor,
            "anchor": app.search.anchor,
            "placeholder": "Search notes, tags, aliases",
            "icon": "search",
            "keys": if focused { serde_json::Value::Null } else { json!(["/"]) },
            "clear": true,
            "grow": 1,
            "min": {"w": "16ch"},
            "aria": "Search notes",
        }),
        Vec::new(),
    )
}

pub fn toolbar(app: &App, env: &Env) -> Node {
    let mut children = Vec::new();
    if app.wide() {
        let mut toggle = icon_button("sidebar", "Toggle file tree", "kn.tree");
        toggle = tsp::set(toggle, "on", json!(!app.tree.hidden));
        children.push(toggle);
    }

    if let Some(connection) = env.vault.connection() {
        let chip = tsp::el(
            "span",
            "kn-vault",
            vec![tsp::text(vec![
                tsp::span("\u{25C6} ", "accent"),
                tsp::span(&connection.name, "strong"),
            ])],
        );
        children.push(tsp::set(chip, "title", json!(connection.root)));
    }

    children.push(search(app));

    let count = env.vault.notes().len();
    let noun = if count == 1 { "note" } else { "notes" };
    children.push(tsp::el(
        "span",
        "kn-count",
        vec![tsp::text(vec![
            tsp::span(&count.to_string(), "mono"),
            tsp::span(&format!(" {noun}"), "muted"),
        ])],
    ));

    let rescan = tsp::set(
        icon_button("repeat", "Rescan vault", "kn.rescan"),
        "busy",
        json!(env.vault.scanning),
    );
    children.push(rescan);
    children.push(labeled("swap", "Switch", "kn.switch"));
    children.push(labeled("log-out", "Disconnect", "kn.disconnect"));

    tsp::keyed(tsp::el("div", "kn-toolbar", children), "tb")
}
