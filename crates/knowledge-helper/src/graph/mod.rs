mod input;
pub mod layout;
mod octree;
pub mod page;
mod persist;
pub mod projection;
mod render;
pub mod state;

pub use layout::{settle, Point3, SETTLE_TICKS, WARM_TICKS};
pub use page::GraphPage;
pub use projection::{note_matches, project_graph, GraphEdge, GraphNode, GraphProjection};

#[cfg(test)]
mod tests;
