use crate::app::{App, Env};
use crate::tsp::{self, Node};
use serde_json::json;

fn item(children: Vec<serde_json::Value>) -> Node {
    tsp::el("span", "kn-foot-item", vec![tsp::text(children)])
}

fn plural(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

pub fn footer(app: &App, env: &Env) -> Node {
    let vault = env.vault;
    let (tone, label) = if vault.scan_error.is_some() {
        ("error", "Needs attention".to_string())
    } else if vault.scanning {
        ("warning", format!("Scanning… {} notes", vault.progress))
    } else {
        ("success", "Connected".to_string())
    };

    let dot = tsp::set(tsp::el("span", "kn-dot", Vec::new()), "tone", json!(tone));
    let mut children = vec![tsp::el(
        "span",
        "kn-foot-item",
        vec![dot, tsp::plain(&label, "")],
    )];

    if let Some(connection) = vault.connection() {
        let root = tsp::el(
            "span",
            "kn-foot-item kn-root",
            vec![tsp::plain(&connection.root, "path")],
        );
        children.push(tsp::set(root, "title", json!(connection.root)));
    }

    let projection = &app.graph.projection;
    let unresolved = projection.missing + projection.ambiguous;
    children.push(item(vec![
        tsp::span(&projection.links.to_string(), "mono"),
        tsp::span(" links · ", "muted"),
        tsp::span(&projection.orphans.to_string(), "mono"),
        tsp::span(" orphans · ", "muted"),
        tsp::span(&unresolved.to_string(), "mono"),
        tsp::span(" unresolved", "muted"),
    ]));

    if let Some(snapshot) = vault.current() {
        if snapshot.truncated {
            children.push(item(vec![tsp::span("Incomplete index", "warning")]));
        } else if !snapshot.warnings.is_empty() {
            let text = plural(snapshot.warnings.len(), "warning", "warnings");
            let warnings = item(vec![tsp::span(&text, "warning")]);
            children.push(tsp::set(
                warnings,
                "title",
                json!(snapshot.warnings.join("\n")),
            ));
        }
    }
    if let Some(error) = &vault.scan_error {
        children.push(tsp::set(
            item(vec![tsp::span("Scan failed", "error")]),
            "title",
            json!(error),
        ));
    }

    let unsaved = app.dirty_count() + env.dirty_elsewhere;
    if unsaved > 0 {
        children.push(item(vec![tsp::span(
            &format!("{unsaved} unsaved"),
            "warning",
        )]));
    }
    if let Some(at) = &vault.scanned_at {
        children.push(item(vec![
            tsp::span("Scanned ", "muted"),
            tsp::span(at, "mono"),
        ]));
    }

    tsp::keyed(tsp::el("div", "kn-footer", children), "ft")
}
