use super::page::{GraphPage, PageState};
use super::state::{GraphState, ViewInput};
use crate::tsp::{self, Node};
use serde_json::json;

pub fn summary(notes: usize, links: usize) -> String {
    format!("{notes} notes · {links} links")
}

fn notice(icon: &str, title: &str, text: &str, tone: Option<&str>) -> Node {
    let mut props = json!({"icon": icon, "title": title, "text": text});
    if let Some(tone) = tone {
        props["tone"] = tone.into();
    }
    tsp::keyed(tsp::node("empty", props, Vec::new()), "notice")
}

fn web(page: &GraphPage, state: &PageState) -> Node {
    let node = tsp::node(
        "web",
        json!({"url": page.url(state), "title": "Knowledge graph"}),
        Vec::new(),
    );
    tsp::keyed(node, "page")
}

pub fn graph_view(graph: &GraphState, input: &ViewInput) -> Node {
    let Some(page) = input.page else {
        return notice(
            "share",
            "The graph is unavailable",
            "The helper started without a data folder.",
            Some("error"),
        );
    };
    if let Some(error) = &graph.page_error {
        return notice(
            "share",
            "The graph could not be written",
            error,
            Some("error"),
        );
    }
    let Some(data) = graph.published() else {
        let (notes, links) = graph
            .pending_counts()
            .unwrap_or((graph.projection.nodes.len(), graph.projection.edges.len()));
        return notice(
            "share",
            "Arranging your graph…",
            &summary(notes, links),
            None,
        );
    };

    web(
        page,
        &PageState {
            data,
            selected: graph.selected.as_deref(),
            neighborhood: graph.neighborhood,
            reduce_motion: input.reduce_motion,
        },
    )
}
