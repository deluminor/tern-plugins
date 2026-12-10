use super::states::connect_form;
use crate::app::{App, Env, Overlay, Pending};
use crate::tsp::{self, Node};
use serde_json::json;

fn button(text: &str, variant: &str, action: &str) -> Node {
    tsp::node(
        "button",
        json!({"text": text, "variant": variant, "actions": {"click": action}}),
        Vec::new(),
    )
}

fn confirm(pending: Pending, env: &Env, app: &App) -> Node {
    let (head, action) = match pending {
        Pending::Disconnect => ("Discard drafts and disconnect?", "Disconnect"),
        Pending::Switch => ("Discard drafts and switch vault?", "Switch vault"),
    };
    let count = app.dirty_count() + env.dirty_elsewhere;
    let text = format!(
        "{count} unsaved {} stay only in this session and will be lost.",
        if count == 1 {
            "note edit"
        } else {
            "note edits"
        }
    );
    let foot = tsp::keyed(
        tsp::el(
            "div",
            "kn-foot-actions",
            vec![
                button("Cancel", "quiet", "kn.cancel"),
                button(action, "danger", "kn.confirm"),
            ],
        ),
        "foot",
    );
    tsp::node(
        "overlay",
        json!({"key": "confirm", "head": head, "icon": "warn", "modal": true, "size": "sm", "foot": "layer.confirm.foot"}),
        vec![tsp::plain(&text, "muted"), foot],
    )
}

fn switch(app: &App) -> Node {
    let mut children = connect_form(&app.hero, app.hero_error.as_deref(), app.choosing);
    children.push(tsp::keyed(button("Cancel", "quiet", "kn.cancel"), "cancel"));
    tsp::node(
        "overlay",
        json!({
            "key": "switch",
            "head": "Switch vault",
            "icon": "swap",
            "meta": "Drafts of the current vault are dropped",
            "modal": true,
            "size": "md",
            "role": "knowledge.switch",
        }),
        children,
    )
}

pub fn layer(app: &App, env: &Env) -> Node {
    let children = match app.overlay {
        Some(Overlay::Confirm(pending)) => vec![confirm(pending, env, app)],
        Some(Overlay::Switch) => vec![switch(app)],
        None => Vec::new(),
    };
    tsp::col("none", children)
}
