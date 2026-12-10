use super::agents::AgentCall;
use super::server::Server;
use super::wire::{self, cells, pane_id, Request};
use crate::app::{App, Conn};
use serde_json::Value;

impl Server {
    pub(super) fn request(&mut self, request: Request) {
        match request {
            Request::Hello { protocol } => {
                if protocol != wire::PROTOCOL as f64 {
                    self.send(wire::log(
                        "warn",
                        &format!("Unsupported protocol {protocol}; speaking 1."),
                    ));
                }
                self.send(wire::ready());
            }
            Request::Open {
                pane,
                cols,
                rows,
                saved,
                root,
                reduce_motion,
            } => {
                let Some(pane) = self.pane(pane) else { return };
                self.reduce_motion = reduce_motion.unwrap_or(false);
                let mut app = App::new(cells(cols), cells(rows));
                if let Some(saved) = saved.filter(Value::is_object) {
                    app.restore(&saved);
                }
                self.panes.insert(pane, app);
                self.sent.remove(&pane);
                self.attach(pane, root);
                self.render(pane, true);
            }
            Request::Key { pane, key } => {
                self.interact(pane, |app, env| app.key(&key, env));
            }
            Request::Event { pane, ev } => {
                self.interact(pane, |app, env| app.event(&ev, env));
            }
            Request::Resize { pane, cols, rows } => {
                self.interact(pane, |app, _| {
                    app.resize(cells(cols), cells(rows));
                    true
                });
            }
            Request::Close { pane } => {
                let Some(pane) = self.pane(pane) else { return };
                self.sent.remove(&pane);
                if let Some(mut app) = self.panes.remove(&pane) {
                    app.cancel_layout();
                }
                if let Some(error) = self.page.as_ref().and_then(|page| page.forget(pane).err()) {
                    self.send(wire::log(
                        "warn",
                        &format!("Graph data cleanup failed: {error}"),
                    ));
                }
            }
            Request::Resync { pane } => {
                let Some(pane) = self.pane(pane) else { return };
                self.sent.remove(&pane);
                self.render(pane, true);
            }
            Request::Prefs { reduce_motion } => {
                self.reduce_motion = reduce_motion.unwrap_or(false);
                self.render_all();
            }
            Request::Agent { id, method, params } => {
                let _ = self.agents.send(AgentCall { id, method, params });
            }
        }
    }

    pub(super) fn pane(&self, pane: f64) -> Option<u64> {
        let id = pane_id(pane);
        if id.is_none() {
            self.send(wire::log("error", &format!("Invalid pane id {pane}.")));
        }
        id
    }

    fn attach(&mut self, pane: u64, root: Option<String>) {
        match (&self.vault.conn, root) {
            (Conn::Ready(_), _) => {
                if self.vault.current().is_some() {
                    self.with_app(pane, |app, env| app.on_snapshot(env));
                    self.commands(pane);
                }
            }
            (Conn::Empty | Conn::Broken { .. }, Some(root)) => self.load(root),
            _ => {}
        }
    }
}
