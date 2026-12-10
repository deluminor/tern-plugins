use crate::engine::{VaultConnection, VaultEntry, VaultHost, VaultNote, VaultSnapshot};
use crate::graph::GraphPage;
use std::sync::Arc;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Conn {
    #[default]
    Empty,
    Opening(String),
    Connecting(String),
    Ready(VaultConnection),
    Broken {
        root: Option<String>,
        reason: String,
    },
}

#[derive(Default)]
pub struct VaultState {
    pub conn: Conn,
    pub snapshot: Option<Arc<VaultSnapshot>>,
    pub scanning: bool,
    pub progress: u64,
    pub scanned_at: Option<String>,
    pub scan_error: Option<String>,
}

impl VaultState {
    pub fn connection(&self) -> Option<&VaultConnection> {
        match &self.conn {
            Conn::Ready(connection) => Some(connection),
            _ => None,
        }
    }

    pub fn current(&self) -> Option<&VaultSnapshot> {
        let connection = self.connection()?;
        self.snapshot
            .as_deref()
            .filter(|snapshot| snapshot.connection.id == connection.id)
    }

    pub fn notes(&self) -> &[VaultNote] {
        self.current().map_or(&[], |snapshot| &snapshot.notes)
    }

    pub fn entries(&self) -> &[VaultEntry] {
        self.current().map_or(&[], |snapshot| &snapshot.entries)
    }

    pub fn has_note(&self, path: &str) -> bool {
        self.notes().iter().any(|note| note.path == path)
    }

    pub fn first_scan(&self) -> bool {
        self.connection().is_some() && self.current().is_none()
    }
}

pub struct Env<'a> {
    pub host: &'a VaultHost,
    pub page: Option<&'a GraphPage>,
    pub vault: &'a VaultState,
    pub reduce_motion: bool,
    pub dirty_elsewhere: usize,
}
