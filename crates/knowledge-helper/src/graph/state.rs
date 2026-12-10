use super::layout::{settle, Point3, SETTLE_TICKS, WARM_TICKS};
use super::page::GraphPage;
use super::projection::{GraphEdge, GraphProjection};
use super::render::graph_view;
use crate::tsp::Node;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::AtomicBool;

#[derive(Clone, Debug, PartialEq)]
pub struct LayoutJob {
    pub id: u64,
    pub count: usize,
    pub edges: Vec<GraphEdge>,
    pub previous: Vec<Option<Point3>>,
    pub ticks: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GraphEffect {
    None,
    Open(String),
    Reproject,
}

pub struct ViewInput<'a> {
    pub reduce_motion: bool,
    pub page: Option<&'a GraphPage>,
}

struct Pending {
    id: u64,
    projection: GraphProjection,
}

struct Published {
    version: u64,
    file: String,
}

pub struct GraphState {
    pub projection: GraphProjection,
    pub positions: Vec<Point3>,
    pub neighborhood: bool,
    pub selected: Option<String>,
    pub page_error: Option<String>,
    version: u64,
    published: Option<Published>,
    pending: Option<Pending>,
    jobs: u64,
}

fn same_shape(left: &GraphProjection, right: &GraphProjection) -> bool {
    fn paths(graph: &GraphProjection) -> HashSet<&str> {
        graph.nodes.iter().map(|node| node.path.as_str()).collect()
    }
    fn links(graph: &GraphProjection) -> HashSet<(&str, &str)> {
        graph
            .edges
            .iter()
            .map(|edge| {
                let source = graph.nodes[edge.source].path.as_str();
                let target = graph.nodes[edge.target].path.as_str();
                (source.min(target), source.max(target))
            })
            .collect()
    }

    left.nodes.len() == right.nodes.len()
        && left.edges.len() == right.edges.len()
        && paths(left) == paths(right)
        && links(left) == links(right)
}

impl GraphState {
    pub fn new() -> Self {
        Self {
            projection: GraphProjection::default(),
            positions: Vec::new(),
            neighborhood: false,
            selected: None,
            page_error: None,
            version: 0,
            published: None,
            pending: None,
            jobs: 0,
        }
    }

    fn placed(&self) -> HashMap<&str, Point3> {
        self.projection
            .nodes
            .iter()
            .zip(&self.positions)
            .map(|(node, point)| (node.path.as_str(), *point))
            .collect()
    }

    pub fn set_projection(&mut self, projection: GraphProjection) -> Option<LayoutJob> {
        if let Some(pending) = self.pending.as_mut() {
            if same_shape(&pending.projection, &projection) {
                pending.projection = projection;
                return None;
            }
        }

        let laid_out = self.positions.len() == self.projection.nodes.len();
        if self.pending.is_none() && laid_out && same_shape(&self.projection, &projection) {
            if projection != self.projection {
                let placed = self.placed();
                self.positions = projection
                    .nodes
                    .iter()
                    .map(|node| placed[node.path.as_str()])
                    .collect();
                self.projection = projection;
                self.version += 1;
            }
            return None;
        }

        let placed = self.placed();
        let previous: Vec<Option<Point3>> = projection
            .nodes
            .iter()
            .map(|node| placed.get(node.path.as_str()).copied())
            .collect();
        self.jobs += 1;
        let job = LayoutJob {
            id: self.jobs,
            count: projection.nodes.len(),
            edges: projection.edges.clone(),
            ticks: if previous.iter().any(Option::is_some) {
                WARM_TICKS
            } else {
                SETTLE_TICKS
            },
            previous,
        };
        self.pending = Some(Pending {
            id: job.id,
            projection,
        });
        Some(job)
    }

    pub fn apply_layout(&mut self, job: u64, positions: Vec<Point3>) {
        let Some(pending) = self.pending.take_if(|pending| pending.id == job) else {
            return;
        };
        if positions.len() != pending.projection.nodes.len() {
            return;
        }

        self.projection = pending.projection;
        self.positions = positions;
        self.version += 1;
    }

    pub fn set_selected(&mut self, path: Option<String>) {
        self.selected = path;
    }

    pub fn pending_counts(&self) -> Option<(usize, usize)> {
        self.pending.as_ref().map(|pending| {
            (
                pending.projection.nodes.len(),
                pending.projection.edges.len(),
            )
        })
    }

    pub fn published(&self) -> Option<&str> {
        self.published
            .as_ref()
            .map(|published| published.file.as_str())
    }

    /// Writes the laid-out graph for the page once per new layout. Returns
    /// whether a file was written.
    pub fn publish(&mut self, page: &GraphPage, pane: u64) -> bool {
        let current = self
            .published
            .as_ref()
            .is_some_and(|published| published.version == self.version);
        if self.version == 0 || current {
            return false;
        }

        let previous = self.published();
        match page.publish(
            pane,
            self.version,
            previous,
            &self.projection,
            &self.positions,
        ) {
            Ok(file) => {
                self.published = Some(Published {
                    version: self.version,
                    file,
                });
                self.page_error = None;
                true
            }
            Err(error) => {
                self.page_error = Some(error.to_string());
                false
            }
        }
    }

    pub fn view(&self, input: &ViewInput) -> Node {
        graph_view(self, input)
    }
}

impl Default for GraphState {
    fn default() -> Self {
        Self::new()
    }
}

pub fn run_layout(job: &LayoutJob, cancel: &AtomicBool) -> Option<Vec<Point3>> {
    settle(job.count, &job.edges, &job.previous, job.ticks, cancel)
}
