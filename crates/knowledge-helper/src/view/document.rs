use super::properties::properties;
use super::relations::relations;
use super::toolbar::icon_button;
use crate::app::drafts::Draft;
use crate::app::{tree, App, Env, Mode};
use crate::tsp::{self, Node};
use serde_json::json;

fn title_of(env: &Env, path: &str) -> String {
    env.vault
        .notes()
        .iter()
        .find(|note| note.path == path)
        .map(|note| note.title.clone())
        .unwrap_or_else(|| path.rsplit('/').next().unwrap_or(path).to_string())
}

fn crumbs(path: &str) -> Node {
    let items: Vec<_> = path
        .split('/')
        .enumerate()
        .map(|(index, part)| json!({"id": format!("c{index}"), "label": part}))
        .collect();
    tsp::node(
        "breadcrumb",
        json!({"key": "crumbs", "variant": "path", "items": items, "max": 4}),
        Vec::new(),
    )
}

fn bar(app: &App, env: &Env, path: &str, draft: &Draft) -> Node {
    let mode = tsp::node(
        "tabs",
        json!({
            "key": "mode",
            "variant": "segmented",
            "active": if app.mode == Mode::Source { "source" } else { "preview" },
            "items": [
                {"id": "preview", "label": [tsp::span("Preview", "")]},
                {"id": "source", "label": [tsp::span("Source", "")]},
            ],
        }),
        Vec::new(),
    );
    let save = if draft.edited() {
        tsp::node(
            "button",
            json!({"text": "Save", "icon": "save", "variant": "primary", "size": "sm", "keys": ["cmd", "s"], "actions": {"click": "kn.save"}}),
            Vec::new(),
        )
    } else {
        tsp::node(
            "button",
            json!({"text": "Saved", "icon": "check", "variant": "quiet", "size": "sm", "disabled": "No unsaved changes"}),
            Vec::new(),
        )
    };
    let heading = tsp::el(
        "div",
        "kn-doc-title",
        vec![tsp::plain(&title_of(env, path), "title"), crumbs(path)],
    );

    let children = vec![
        heading,
        mode,
        save,
        icon_button("copy", "Copy path", "kn.copypath"),
        icon_button("layers", "Copy as context", "kn.context"),
        icon_button("open", "Open in Tern file block", "kn.openfile"),
        icon_button("x", "Close note (Esc)", "kn.close"),
    ];
    tsp::keyed(tsp::el("div", "kn-doc-bar", children), "bar")
}

fn banner(key: &str, tone: &str, title: &str, text: &str, actions: Vec<Node>) -> Node {
    tsp::node(
        "empty",
        json!({"key": key, "variant": "inline", "frame": true, "tone": tone, "title": title, "text": text}),
        actions,
    )
}

fn quiet(text: &str, action: &str) -> Node {
    tsp::node(
        "button",
        json!({"text": text, "variant": "quiet", "size": "sm", "actions": {"click": action}}),
        Vec::new(),
    )
}

fn body(app: &App, draft: &Draft) -> Node {
    if app.mode == Mode::Source {
        return tsp::node(
            "editor",
            json!({
                "key": "editor",
                "text": draft.field.text,
                "cursor": draft.field.cursor,
                "anchor": draft.field.anchor,
                "lang": "markdown",
                "placeholder": "Empty note",
                "grow": 1,
                "aria": "Note source",
            }),
            Vec::new(),
        );
    }
    if app.preview_too_large {
        return tsp::node(
            "empty",
            json!({
                "key": "too-large",
                "icon": "file",
                "title": "This note is too large to preview",
                "text": "Switch to Source, or open it in a Tern file block.",
                "grow": 1,
            }),
            Vec::new(),
        );
    }
    let blocks = app
        .doc
        .as_ref()
        .map(|doc| doc.blocks.clone())
        .unwrap_or_default();
    let content = tsp::el("div", "kn-md", blocks);
    tsp::node("scroll", json!({"key": "view", "grow": 1}), vec![content])
}

fn placeholder(app: &App, env: &Env) -> Vec<Node> {
    let none = tree::visible(env.vault.notes(), &app.search.text).is_empty();
    let (title, text) = if none {
        (
            "No notes match this search.",
            "Clear the search or try another word.",
        )
    } else {
        ("No note open", "Pick a note in the tree or the graph.")
    };
    vec![tsp::node(
        "empty",
        json!({"key": "pick", "icon": "note", "title": title, "text": text}),
        Vec::new(),
    )]
}

pub fn document(app: &App, env: &Env) -> Vec<Node> {
    let Some(path) = app.selected.as_deref() else {
        return placeholder(app, env);
    };
    let mut children = Vec::new();
    if let Some(error) = &app.note_error {
        children.push(banner(
            "error",
            "error",
            "Something went wrong",
            error,
            vec![quiet("Dismiss", "kn.dismiss")],
        ));
    }
    let Some(draft) = app.draft() else {
        return children;
    };

    children.insert(0, bar(app, env, path, draft));
    if draft.conflict {
        children.push(banner(
            "conflict",
            "warning",
            "This note changed on disk.",
            "Your edits are kept as a draft.",
            vec![quiet("Reload from disk", "kn.reload")],
        ));
    }
    if let Some(props) = app.doc.as_ref().and_then(|doc| properties(&doc.properties)) {
        children.push(props);
    }
    children.push(body(app, draft));
    children.push(relations(app, env, path));
    children
}
