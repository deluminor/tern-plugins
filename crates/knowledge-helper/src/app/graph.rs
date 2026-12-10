use super::{App, Cmd, Env, Region};
use crate::graph::state::GraphEffect;
use crate::graph::{project_graph, Point3};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

impl App {
    pub fn reproject(&mut self, env: &Env) {
        let projection = project_graph(
            env.vault.notes(),
            self.selected.as_deref(),
            &self.search.text,
            self.graph.neighborhood,
        );
        self.graph.set_selected(self.selected.clone());
        if let Some(job) = self.graph.set_projection(projection) {
            self.cancel_layout();
            let cancel = Arc::new(AtomicBool::new(false));
            self.layout_cancel = Some(cancel.clone());
            self.out.cmds.push(Cmd::Layout(job, cancel));
        }
    }

    pub fn layout_done(&mut self, job: u64, positions: Option<Vec<Point3>>) {
        if let Some(positions) = positions {
            self.graph.apply_layout(job, positions);
        }
    }

    pub fn graph_action(&mut self, act: &str, value: &str, env: &Env) {
        let effect = self.graph.handle_action(act, value);
        self.graph_effect(effect, env);
    }

    pub fn graph_key(&mut self, name: &str, env: &Env) -> bool {
        let effect = self.graph.handle_key(name);
        let handled = effect != GraphEffect::None;
        self.graph_effect(effect, env);
        handled
    }

    fn graph_effect(&mut self, effect: GraphEffect, env: &Env) {
        match effect {
            GraphEffect::None => {}
            GraphEffect::Open(path) => {
                self.focus = Region::Graph;
                self.open_note(&path, env);
            }
            GraphEffect::Reproject => self.reproject(env),
        }
    }
}
