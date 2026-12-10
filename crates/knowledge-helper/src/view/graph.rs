use crate::app::{App, Env};
use crate::graph::state::ViewInput;
use crate::tsp::{self, Node};

pub fn graph(app: &App, env: &Env) -> Vec<Node> {
    let input = ViewInput {
        reduce_motion: env.reduce_motion,
        page: env.page,
    };
    vec![tsp::keyed(app.graph.view(&input), "g")]
}
