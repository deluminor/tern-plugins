use super::*;
use crate::engine::types::*;
use std::sync::atomic::AtomicBool;

mod page;
mod state;

fn note(path: &str, links: &[&str]) -> VaultNote {
    VaultNote {
        path: path.into(),
        title: path
            .trim_end_matches(".md")
            .rsplit('/')
            .next()
            .unwrap()
            .into(),
        aliases: Vec::new(),
        tags: Vec::new(),
        links: links
            .iter()
            .map(|target| VaultLink {
                target: (*target).into(),
                kind: "wiki".into(),
            })
            .collect(),
    }
}

fn vault() -> Vec<VaultNote> {
    vec![
        note("Home.md", &["Work/Plan", "Health/Sport", "Ghost"]),
        note("Work/Plan.md", &["Home"]),
        note("Health/Sport.md", &[]),
        note("Lonely.md", &[]),
    ]
}

#[test]
fn projection_dedupes_undirected_links_and_counts_stats() {
    let graph = project_graph(&vault(), None, "", false);
    assert_eq!(graph.nodes.len(), 4);
    assert_eq!(graph.edges.len(), 2);
    assert_eq!(graph.links, 2);
    assert_eq!(graph.orphans, 1);
    assert_eq!(graph.missing, 1);
    assert_eq!(graph.nodes[0].path, "Home.md");
    assert_eq!(graph.nodes[0].degree, 2);
    let sport = graph.index_of("Health/Sport.md").unwrap();
    assert_eq!(graph.nodes[sport].group, "Health");
    assert_eq!(graph.nodes[graph.index_of("Lonely.md").unwrap()].group, "");
}

#[test]
fn neighborhood_keeps_the_selection_and_its_direct_links() {
    let graph = project_graph(&vault(), Some("Work/Plan.md"), "", true);
    let paths: Vec<_> = graph.nodes.iter().map(|node| node.path.as_str()).collect();
    assert_eq!(paths, ["Home.md", "Work/Plan.md"]);
    assert_eq!(graph.edges.len(), 1);
    assert_eq!(graph.neighbors(1).into_iter().collect::<Vec<_>>(), [0]);
}

#[test]
fn picking_a_note_keeps_the_node_order() {
    let notes = vault();
    let order = |selected: Option<&str>| -> Vec<String> {
        project_graph(&notes, selected, "", false)
            .nodes
            .into_iter()
            .map(|node| node.path)
            .collect()
    };
    assert_eq!(order(None), order(Some("Lonely.md")));
    assert_eq!(order(None), order(Some("Work/Plan.md")));
}

#[test]
fn query_filters_by_title_path_alias_and_tag() {
    let mut notes = vault();
    notes[3].tags.push("solitude".into());
    assert_eq!(project_graph(&notes, None, "SOLI", false).nodes.len(), 1);
    assert_eq!(project_graph(&notes, None, "health/", false).total, 1);
    assert!(project_graph(&notes, None, "nothing-here", false)
        .nodes
        .is_empty());
}

#[test]
fn layout_is_deterministic_finite_and_keeps_linked_nodes_closer() {
    let graph = project_graph(&vault(), None, "", false);
    let first = settle(
        graph.nodes.len(),
        &graph.edges,
        &[],
        SETTLE_TICKS,
        &AtomicBool::new(false),
    )
    .unwrap();
    let second = settle(
        graph.nodes.len(),
        &graph.edges,
        &[],
        SETTLE_TICKS,
        &AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(first, second);
    assert!(first.iter().flatten().all(|value| value.is_finite()));
    let distance = |a: usize, b: usize| {
        (0..3)
            .map(|axis| (first[a][axis] - first[b][axis]).powi(2))
            .sum::<f32>()
            .sqrt()
    };
    let home = graph.index_of("Home.md").unwrap();
    let plan = graph.index_of("Work/Plan.md").unwrap();
    let lonely = graph.index_of("Lonely.md").unwrap();
    assert!(distance(home, plan) < distance(home, lonely));
}

#[test]
fn layout_warm_starts_from_previous_positions() {
    let previous = vec![Some([100., 10., 0.]), Some([-100., 10., 0.]), None];
    let positions = settle(3, &[], &previous, 0, &AtomicBool::new(false)).unwrap();
    assert_eq!(positions.len(), 3);
    assert!((positions[0][0] - positions[1][0] - 200.).abs() < 0.01);
    assert_eq!(positions[0][1], positions[1][1]);
}

#[test]
fn cancelled_layouts_stop() {
    assert!(
        settle(2, &[], &[], 10, &AtomicBool::new(true)).is_none(),
        "a cancelled layout stops"
    );
}
