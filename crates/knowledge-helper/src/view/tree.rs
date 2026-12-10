use super::ids;
use super::toolbar::icon_button;
use crate::app::tree::{self, Row};
use crate::app::{App, Env, Region};
use crate::tsp::{self, Node};
use serde_json::json;

const MAX_DEPTH_CLASS: usize = 12;

fn item(row: &Row, app: &App) -> Node {
    let icon = match (row.folder, row.open) {
        (true, true) => "folder-open",
        (true, false) => "folder",
        (false, _) => "markdown",
    };
    let dirty = !row.folder && app.drafts.get(&row.path).is_some_and(|draft| draft.dirty());
    let mut props = json!({
        "key": ids::encode_key(&row.path),
        "label": [tsp::span(&row.name, "")],
        "icon": icon,
        "role": format!("knowledge.depth-{}", row.depth.min(MAX_DEPTH_CLASS)),
        "title": row.path,
    });
    if dirty {
        props["value"] = json!([tsp::span("\u{25CF}", "warning")]);
        props["title"] = json!(format!("{} · unsaved", row.path));
    }
    if app.tree.cursor.as_deref() == Some(row.path.as_str()) && app.focus == Region::Tree {
        props["mark"] = json!("pick");
    }
    tsp::node("item", props, Vec::new())
}

pub fn tree(app: &App, env: &Env) -> Vec<Node> {
    let notes = env.vault.notes();
    let visible = tree::visible(notes, &app.search.text);
    let searching = !app.search.text.trim().is_empty();
    let rows = tree::rows(&visible, &app.tree.expanded, searching);

    let all_open = !app.tree.expanded.is_empty();
    let fold = if all_open {
        icon_button("folder-minus", "Collapse all folders", "kn.folders")
    } else {
        icon_button("folder-plus", "Expand all folders", "kn.folders")
    };
    let head = tsp::keyed(
        tsp::el(
            "div",
            "kn-pane-head",
            vec![tsp::plain("Files", "muted"), fold],
        ),
        "head",
    );

    let selected = app
        .selected
        .as_deref()
        .map(|path| format!("{}.{}", ids::TREE_LIST, ids::encode_key(path)));
    let list = tsp::node(
        "list",
        json!({
            "key": "list",
            "selected": selected,
            "empty": [tsp::span("No notes match this search.", "muted")],
            "grow": 1,
        }),
        rows.iter().map(|row| item(row, app)).collect(),
    );

    vec![head, list]
}
