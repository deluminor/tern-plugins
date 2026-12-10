use super::agents::{self, AgentCall};
use super::jobs::Msg;
use super::wire;
use super::{ChangeSource, Options};
use crate::app::{App, Conn, Env, VaultState};
use crate::engine::VaultHost;
use crate::graph::GraphPage;
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};

const GRAPH_DIR: &str = "graph";

pub struct Server {
    pub(super) host: VaultHost,
    pub(super) vault: VaultState,
    pub(super) panes: BTreeMap<u64, App>,
    pub(super) out: Sender<Value>,
    pub(super) tx: Sender<Msg>,
    pub(super) options: Options,
    pub(super) reduce_motion: bool,
    pub(super) watcher: Option<Box<dyn ChangeSource>>,
    pub(super) generation: u64,
    pub(super) rescan: bool,
    pub(super) previous: Option<Conn>,
    pub(super) sent: BTreeMap<u64, (Value, usize)>,
    pub(super) agents: Sender<AgentCall>,
    pub(super) page: Option<GraphPage>,
}

impl Server {
    pub fn new(out: Sender<Value>, tx: Sender<Msg>, options: Options) -> Self {
        let host = VaultHost::new();
        let agents = agents::start(host.clone(), out.clone());
        let page = options.data.as_deref().and_then(|dir| {
            GraphPage::install(&dir.join(GRAPH_DIR))
                .map_err(|error| {
                    let _ = out.send(wire::log(
                        "error",
                        &format!("Graph page setup failed: {error}"),
                    ));
                })
                .ok()
        });
        Self {
            host,
            vault: VaultState::default(),
            panes: BTreeMap::new(),
            out,
            tx,
            options,
            reduce_motion: false,
            watcher: None,
            generation: 0,
            rescan: false,
            previous: None,
            sent: BTreeMap::new(),
            agents,
            page,
        }
    }

    pub fn run(mut self, rx: Receiver<Msg>) {
        loop {
            match rx.recv_timeout(self.options.tick) {
                Ok(Msg::Eof) | Err(RecvTimeoutError::Disconnected) => break,
                Ok(msg) => self.handle(msg),
                Err(RecvTimeoutError::Timeout) => {}
            }
            self.tick();
        }

        for app in self.panes.values_mut() {
            app.cancel_layout();
        }
        let _ = self.host.cancel();
    }

    pub(super) fn send(&self, reply: Value) {
        let _ = self.out.send(reply);
    }

    fn handle(&mut self, msg: Msg) {
        match msg {
            Msg::Request(request) => self.request(*request),
            Msg::Bad(error) => self.send(wire::log("error", &error)),
            Msg::Eof => {}
            other => self.background(other),
        }
    }

    pub(super) fn with_app<T>(
        &mut self,
        pane: u64,
        work: impl FnOnce(&mut App, &Env) -> T,
    ) -> Option<T> {
        let dirty_elsewhere = self
            .panes
            .iter()
            .filter(|(id, _)| **id != pane)
            .map(|(_, app)| app.dirty_count())
            .sum();
        let env = Env {
            host: &self.host,
            page: self.page.as_ref(),
            vault: &self.vault,
            reduce_motion: self.reduce_motion,
            dirty_elsewhere,
        };
        let app = self.panes.get_mut(&pane)?;
        Some(work(app, &env))
    }

    pub(super) fn interact(&mut self, pane: f64, work: impl FnOnce(&mut App, &Env) -> bool) {
        let Some(pane) = self.pane(pane) else { return };
        let Some(changed) = self.with_app(pane, work) else {
            self.send(wire::log("warn", &format!("Unknown pane {pane}.")));
            return;
        };
        if self.commands(pane) {
            self.render_all();
        } else {
            self.render(pane, changed);
        }
    }
}
