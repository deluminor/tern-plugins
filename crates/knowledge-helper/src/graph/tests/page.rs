use super::state::{graph, laid_out};
use crate::graph::page::{data_script, GraphPage, PageState};
use crate::graph::state::{GraphState, ViewInput};
use serde_json::Value;
use std::fs;

fn names(dir: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("data-"))
        .collect();
    names.sort();
    names
}

fn kind(node: &Value) -> &str {
    node["k"].as_str().unwrap_or_default()
}

#[test]
fn install_writes_the_page_and_clears_stale_data() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("data-9-1.js"), "stale").unwrap();
    GraphPage::install(dir.path()).unwrap();
    assert!(fs::read_to_string(dir.path().join("index.html"))
        .unwrap()
        .contains("main.js"));
    assert!(dir.path().join("simulation.js").exists());
    assert!(names(dir.path()).is_empty());
}

#[test]
fn the_data_script_carries_nodes_positions_and_edges() {
    let state = laid_out(graph(&["a.md", "b \"q\".md"], &[(0, 1)]));
    let script = data_script(&state.projection, &state.positions);
    let json = script
        .strip_prefix("KG.load(")
        .and_then(|rest| rest.strip_suffix(");\n"))
        .unwrap();
    let data: Value = serde_json::from_str(json).unwrap();
    assert_eq!(data["nodes"][1][0], "b \"q\".md");
    assert_eq!(data["nodes"][1][2], 1);
    assert_eq!(data["positions"].as_array().unwrap().len(), 6);
    assert_eq!(data["edges"], serde_json::json!([0, 1]));
}

#[test]
fn publishing_writes_once_per_layout_and_keeps_one_previous_file() {
    let dir = tempfile::tempdir().unwrap();
    let page = GraphPage::install(dir.path()).unwrap();
    let mut state = GraphState::new();
    assert!(!state.publish(&page, 3), "nothing is laid out yet");

    let mut state_two = laid_out(graph(&["a.md"], &[]));
    assert!(state_two.publish(&page, 3));
    assert!(
        !state_two.publish(&page, 3),
        "an unchanged graph is not rewritten"
    );
    let first = state_two.published().unwrap().to_string();
    assert!(
        first.starts_with("data-") && first.ends_with("-3-1.js"),
        "{first}"
    );

    for paths in [&["a.md", "b.md"][..], &["a.md", "b.md", "c.md"][..]] {
        let job = state_two.set_projection(graph(paths, &[])).unwrap();
        state_two.apply_layout(job.id, vec![[0.; 3]; paths.len()]);
        assert!(state_two.publish(&page, 3));
    }
    let kept: Vec<String> = names(dir.path());
    assert_eq!(kept.len(), 2);
    assert!(kept[0].ends_with("-3-2.js") && kept[1].ends_with("-3-3.js"));

    state = laid_out(graph(&["x.md"], &[]));
    state.publish(&page, 4);
    page.forget(3).unwrap();
    let left = names(dir.path());
    assert_eq!(left.len(), 1);
    assert!(left[0].ends_with("-4-1.js"));
}

#[test]
fn the_url_hash_carries_data_selection_scope_and_motion() {
    let dir = tempfile::tempdir().unwrap();
    let spaced = dir.path().join("Application Support");
    let page = GraphPage::install(&spaced).unwrap();
    let url = page.url(&PageState {
        data: "data-ab12-1-2.js",
        selected: Some("Нотатки/a b&c.md"),
        neighborhood: true,
        reduce_motion: false,
    });
    assert!(url.starts_with("file:///"));
    assert!(url.contains("/Application%20Support/index.html#d=data-ab12-1-2.js&s="));
    assert!(url.contains("a%20b%26c.md"));
    assert!(url.ends_with("&n=1&m=0"));
    assert!(url.is_ascii());
}

#[test]
fn the_view_is_a_notice_until_the_graph_is_published_then_a_web_page() {
    let dir = tempfile::tempdir().unwrap();
    let page = GraphPage::install(dir.path()).unwrap();
    let mut state = laid_out(graph(&["a.md"], &[]));
    let input = ViewInput {
        reduce_motion: true,
        page: Some(&page),
    };
    assert_eq!(kind(&state.view(&input)), "empty");

    state.publish(&page, 1);
    state.set_selected(Some("a.md".into()));
    let view = state.view(&input);
    assert_eq!(kind(&view), "web");
    let url = view["p"]["url"].as_str().unwrap();
    let data = state.published().unwrap();
    assert!(url.contains(&format!("#d={data}&s=a.md&n=0&m=1")));

    let without = ViewInput {
        reduce_motion: false,
        page: None,
    };
    assert_eq!(kind(&state.view(&without)), "empty");
}

#[test]
fn a_new_helper_run_never_reuses_a_data_name() {
    let dir = tempfile::tempdir().unwrap();
    let mut first = laid_out(graph(&["a.md"], &[]));
    first.publish(&GraphPage::install(dir.path()).unwrap(), 1);
    let mut second = laid_out(graph(&["a.md"], &[]));
    second.publish(&GraphPage::install(dir.path()).unwrap(), 1);
    assert_ne!(first.published(), second.published());
}
