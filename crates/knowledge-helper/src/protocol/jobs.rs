use super::wire::Request;
use super::Chooser;
use crate::engine::{read_image, ConnectionState, VaultConnection, VaultHost, VaultSnapshot};
use crate::graph::state::{run_layout, LayoutJob};
use crate::graph::Point3;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::thread;

pub enum Msg {
    Request(Box<Request>),
    Bad(String),
    Eof,
    Loaded {
        root: String,
        result: Result<ConnectionState, String>,
    },
    Connected {
        pane: u64,
        result: Result<VaultConnection, String>,
    },
    Scanned {
        generation: u64,
        result: Result<VaultSnapshot, String>,
    },
    Laid {
        pane: u64,
        job: u64,
        positions: Option<Vec<Point3>>,
    },
    Image {
        pane: u64,
        path: String,
        result: Result<(Vec<u8>, String), String>,
    },
    Chosen {
        pane: u64,
        result: Result<Option<String>, String>,
    },
}

fn spawn(tx: &Sender<Msg>, work: impl FnOnce() -> Msg + Send + 'static) {
    let tx = tx.clone();
    thread::spawn(move || {
        let _ = tx.send(work());
    });
}

pub fn load(tx: &Sender<Msg>, host: &VaultHost, root: String) {
    let host = host.clone();
    spawn(tx, move || Msg::Loaded {
        result: host.load_root(Some(&root)),
        root,
    });
}

pub fn connect(tx: &Sender<Msg>, host: &VaultHost, pane: u64, path: String) {
    let host = host.clone();
    spawn(tx, move || Msg::Connected {
        pane,
        result: host.connect_root(&path),
    });
}

pub fn scan(tx: &Sender<Msg>, host: &VaultHost, generation: u64) {
    let host = host.clone();
    spawn(tx, move || Msg::Scanned {
        generation,
        result: host.scan(),
    });
}

pub fn layout(tx: &Sender<Msg>, pane: u64, job: LayoutJob, cancel: Arc<AtomicBool>) {
    spawn(tx, move || Msg::Laid {
        pane,
        job: job.id,
        positions: run_layout(&job, &cancel),
    });
}

pub fn image(tx: &Sender<Msg>, pane: u64, root: PathBuf, path: String) {
    spawn(tx, move || Msg::Image {
        pane,
        result: read_image(&root, &path).map(|(bytes, mime)| (bytes, mime.to_string())),
        path,
    });
}

pub fn choose(tx: &Sender<Msg>, pane: u64, chooser: Chooser) {
    spawn(tx, move || Msg::Chosen {
        pane,
        result: chooser(),
    });
}
