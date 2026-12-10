use crate::graph::layout::Point3;
use crate::graph::projection::{GraphEdge, GraphNode, GraphProjection};
use crate::graph::state::{run_layout, GraphEffect, GraphState};
use crate::graph::{SETTLE_TICKS, WARM_TICKS};
use std::sync::atomic::AtomicBool;

pub fn graph(paths: &[&str], links: &[(usize, usize)]) -> GraphProjection {
    let mut degree = vec![0; paths.len()];
    for (source, target) in links {
        degree[*source] += 1;
        degree[*target] += 1;
    }
    GraphProjection {
        nodes: paths
            .iter()
            .zip(degree)
            .map(|(path, degree)| GraphNode {
                path: (*path).into(),
                title: path.trim_end_matches(".md").into(),
                group: String::new(),
                degree,
            })
            .collect(),
        edges: links
            .iter()
            .map(|(source, target)| GraphEdge {
                source: *source,
                target: *target,
            })
            .collect(),
        total: paths.len(),
        links: links.len(),
        ..Default::default()
    }
}

pub fn laid_out(projection: GraphProjection) -> GraphState {
    let mut state = GraphState::new();
    let job = state
        .set_projection(projection)
        .expect("first projection lays out");
    let positions = run_layout(&job, &AtomicBool::new(false)).unwrap();
    state.apply_layout(job.id, positions);
    state
}

fn position_of(state: &GraphState, path: &str) -> Point3 {
    state.positions[state.projection.index_of(path).unwrap()]
}

#[test]
fn identical_node_and_edge_sets_swap_without_relayout_and_keep_positions() {
    let mut state = laid_out(graph(&["a.md", "b.md", "c.md"], &[(0, 1), (1, 2)]));
    let before = position_of(&state, "c.md");

    let mut reordered = graph(&["c.md", "a.md", "b.md"], &[(2, 1), (0, 2)]);
    reordered.orphans = 7;
    assert_eq!(state.set_projection(reordered), None);
    assert_eq!(state.projection.orphans, 7);
    assert_eq!(position_of(&state, "c.md"), before);
}

#[test]
fn a_changed_set_relayouts_warm_from_previous_positions_by_path() {
    let mut state = laid_out(graph(&["a.md", "b.md"], &[(0, 1)]));
    let a = position_of(&state, "a.md");

    let job = state
        .set_projection(graph(&["new.md", "a.md", "b.md"], &[(1, 2), (0, 1)]))
        .expect("a new node relayouts");
    assert_eq!(job.ticks, WARM_TICKS);
    assert_eq!(job.previous[0], None);
    assert_eq!(job.previous[1], Some(a));
    assert_eq!(state.pending_counts(), Some((3, 2)));
    assert_eq!(
        state.projection.nodes.len(),
        2,
        "the old graph stays until the layout lands"
    );

    let dropped_link = graph(&["a.md", "b.md"], &[]);
    let mut fresh = laid_out(graph(&["a.md", "b.md"], &[(0, 1)]));
    assert!(
        fresh.set_projection(dropped_link).is_some(),
        "edge changes relayout too"
    );
    let cold = GraphState::new()
        .set_projection(graph(&["x.md"], &[]))
        .unwrap();
    assert_eq!(cold.ticks, SETTLE_TICKS);
}

#[test]
fn stale_layouts_are_ignored_and_the_latest_one_lands() {
    let mut state = laid_out(graph(&["a.md"], &[]));
    let stale = state.set_projection(graph(&["a.md", "b.md"], &[])).unwrap();
    let latest = state
        .set_projection(graph(&["a.md", "b.md", "c.md"], &[]))
        .unwrap();

    state.apply_layout(stale.id, vec![[0.; 3]; 2]);
    assert_eq!(state.projection.nodes.len(), 1);
    state.apply_layout(latest.id, vec![[1.; 3]; 3]);
    assert_eq!(state.projection.nodes.len(), 3);
    assert_eq!(state.pending_counts(), None);
}

#[test]
fn actions_open_paths_and_toggle_the_neighborhood() {
    let mut state = laid_out(graph(&["a.md", "b.md"], &[(0, 1)]));
    assert_eq!(
        state.handle_action("g.open", "a.md"),
        GraphEffect::Open("a.md".into())
    );
    assert_eq!(state.handle_action("g.open", ""), GraphEffect::None);
    assert_eq!(
        state.handle_action("g.neighborhood", ""),
        GraphEffect::Reproject
    );
    assert!(state.neighborhood);
    assert_eq!(state.handle_key("n"), GraphEffect::Reproject);
    assert!(!state.neighborhood);

    assert_eq!(state.handle_key("enter"), GraphEffect::None);
    state.set_selected(Some("b.md".into()));
    assert_eq!(state.handle_key("enter"), GraphEffect::Open("b.md".into()));
}

#[test]
fn save_and_restore_keep_the_neighborhood_toggle() {
    let mut state = GraphState::new();
    state.neighborhood = true;
    let mut restored = GraphState::new();
    restored.restore(&state.save());
    assert!(restored.neighborhood);
    restored.restore(&serde_json::json!({"neighborhood": "yes"}));
    assert!(
        restored.neighborhood,
        "a malformed value keeps the current one"
    );
}
