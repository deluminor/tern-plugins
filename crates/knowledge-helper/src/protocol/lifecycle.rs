use super::jobs::{self, Msg};
use super::server::Server;
use crate::app::{clock, Cmd, Conn};
use crate::engine::{ConnectionState, VaultConnection};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::Arc;

impl Server {
    pub(super) fn commands(&mut self, pane: u64) -> bool {
        let Some(cmds) = self
            .panes
            .get_mut(&pane)
            .map(|app| std::mem::take(&mut app.out.cmds))
        else {
            return false;
        };

        let mut broadcast = false;
        for cmd in cmds {
            match cmd {
                Cmd::Connect(path) => {
                    self.previous = Some(std::mem::replace(
                        &mut self.vault.conn,
                        Conn::Connecting(path.clone()),
                    ));
                    jobs::connect(&self.tx, &self.host, pane, path);
                    broadcast = true;
                }
                Cmd::Choose => jobs::choose(&self.tx, pane, self.options.chooser.clone()),
                Cmd::Disconnect => {
                    self.disconnect(pane);
                    broadcast = true;
                }
                Cmd::Rescan => {
                    self.start_scan();
                    broadcast = true;
                }
                Cmd::Retry => {
                    if let Conn::Broken {
                        root: Some(root), ..
                    } = &self.vault.conn
                    {
                        self.load(root.clone());
                        broadcast = true;
                    }
                }
                Cmd::Layout(job, cancel) => jobs::layout(&self.tx, pane, job, cancel),
                Cmd::Image(path) => {
                    if let Some(connection) = self.vault.connection() {
                        jobs::image(&self.tx, pane, PathBuf::from(&connection.root), path);
                    }
                }
            }
        }
        broadcast
    }

    pub(super) fn background(&mut self, msg: Msg) {
        match msg {
            Msg::Loaded { root, result } => {
                if self.vault.conn != Conn::Opening(root.clone()) {
                    return;
                }
                match result {
                    Ok(ConnectionState::Ready(connection)) => self.ready(connection),
                    Ok(ConnectionState::Empty) => self.vault.conn = Conn::Empty,
                    Ok(ConnectionState::Broken(reason)) | Err(reason) => {
                        self.vault.conn = Conn::Broken {
                            root: Some(root),
                            reason,
                        };
                    }
                }
                self.render_all();
            }
            Msg::Connected { pane, result } => {
                match result {
                    Ok(connection) => {
                        for app in self.panes.values_mut() {
                            app.reset_vault();
                        }
                        if let Some(app) = self.panes.get_mut(&pane) {
                            app.connected();
                            app.effect(json!({"t": "kv", "key": "root", "value": connection.root}));
                        }
                        self.ready(connection);
                    }
                    Err(reason) => {
                        self.vault.conn = self.previous.take().unwrap_or_default();
                        if let Some(app) = self.panes.get_mut(&pane) {
                            app.connect_failed(reason);
                        }
                    }
                }
                self.render_all();
            }
            Msg::Scanned { generation, result } => self.scanned(generation, result),
            Msg::Laid {
                pane,
                job,
                positions,
            } => {
                if self
                    .with_app(pane, |app, _| app.layout_done(job, positions))
                    .is_some()
                {
                    self.render(pane, true);
                }
            }
            Msg::Image { pane, path, result } => {
                if self
                    .with_app(pane, |app, _| app.image_loaded(path, result))
                    .is_some()
                {
                    self.render(pane, true);
                }
            }
            Msg::Chosen { pane, result } => {
                if self.with_app(pane, |app, _| app.chosen(result)).is_some() {
                    self.commands(pane);
                    self.render_all();
                }
            }
            Msg::Request(_) | Msg::Bad(_) | Msg::Eof => {}
        }
    }

    pub(super) fn tick(&mut self) {
        if self
            .watcher
            .as_ref()
            .is_some_and(|watcher| watcher.changed())
        {
            self.start_scan();
        }
        if self.vault.scanning {
            let progress = self.host.scan_progress();
            if progress != self.vault.progress {
                self.vault.progress = progress;
                self.render_all();
            }
        }
    }

    pub(super) fn load(&mut self, root: String) {
        self.vault.conn = Conn::Opening(root.clone());
        jobs::load(&self.tx, &self.host, root);
    }

    fn ready(&mut self, connection: VaultConnection) {
        self.watcher = Some((self.options.watch)(Path::new(&connection.root)));
        self.vault.conn = Conn::Ready(connection);
        self.vault.scanning = false;
        self.rescan = false;
        self.start_scan();
    }

    fn start_scan(&mut self) {
        if self.vault.connection().is_none() {
            return;
        }
        if self.vault.scanning {
            self.rescan = true;
            return;
        }
        self.generation += 1;
        self.vault.scanning = true;
        self.vault.progress = 0;
        jobs::scan(&self.tx, &self.host, self.generation);
    }

    fn scanned(&mut self, generation: u64, result: Result<crate::engine::VaultSnapshot, String>) {
        if generation != self.generation {
            return;
        }
        self.vault.scanning = false;
        match result {
            Ok(snapshot) => {
                let current = self
                    .vault
                    .connection()
                    .map(|connection| connection.id.clone());
                if current.as_deref() != Some(snapshot.connection.id.as_str()) {
                    return;
                }
                self.vault.snapshot = Some(Arc::new(snapshot));
                self.vault.scanned_at = Some(clock::now());
                self.vault.scan_error = None;
                let panes: Vec<u64> = self.panes.keys().copied().collect();
                for pane in panes {
                    self.with_app(pane, |app, env| app.on_snapshot(env));
                    self.commands(pane);
                }
            }
            Err(error) => self.vault.scan_error = Some(error),
        }

        if std::mem::take(&mut self.rescan) {
            self.start_scan();
        }
        self.render_all();
    }

    fn disconnect(&mut self, pane: u64) {
        if let Err(error) = self.host.disconnect() {
            if let Some(app) = self.panes.get_mut(&pane) {
                app.toast("error", &error);
            }
            return;
        }
        self.watcher = None;
        self.generation += 1;
        self.vault = Default::default();
        for app in self.panes.values_mut() {
            app.reset_vault();
        }
        if let Some(app) = self.panes.get_mut(&pane) {
            app.effect(json!({"t": "kv", "key": "root", "value": null}));
        }
    }
}
