#![allow(dead_code)]

use knowledge::protocol::{serve, ChangeSource, Options};
use knowledge::view::ids;
use serde_json::{json, Value};
use std::io::{self, BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

mod patch;
mod query;
pub use query::*;

const WAIT: Duration = Duration::from_secs(10);

struct ChannelReader {
    rx: Receiver<Vec<u8>>,
    buffer: Vec<u8>,
    at: usize,
}

impl Read for ChannelReader {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let available = self.fill_buf()?;
        let count = available.len().min(out.len());
        out[..count].copy_from_slice(&available[..count]);
        self.consume(count);
        Ok(count)
    }
}

impl BufRead for ChannelReader {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        if self.at >= self.buffer.len() {
            self.buffer = self.rx.recv().unwrap_or_default();
            self.at = 0;
        }
        Ok(&self.buffer[self.at..])
    }

    fn consume(&mut self, amount: usize) {
        self.at += amount;
    }
}

struct LineWriter {
    tx: Sender<Value>,
    pending: Vec<u8>,
}

impl Write for LineWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        for chunk in bytes.split_inclusive(|byte| *byte == b'\n') {
            self.pending.extend_from_slice(chunk);
            if chunk.ends_with(b"\n") {
                let line = std::mem::take(&mut self.pending);
                let value = serde_json::from_slice(&line).expect("helper wrote invalid JSON");
                let _ = self.tx.send(value);
            }
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct Flag(Arc<AtomicBool>);

impl ChangeSource for Flag {
    fn changed(&self) -> bool {
        self.0.swap(false, Ordering::SeqCst)
    }
}

pub struct Harness {
    input: Option<Sender<Vec<u8>>>,
    output: Receiver<Value>,
    pub seen: Vec<Value>,
    views: patch::Views,
    pub changes: Arc<AtomicBool>,
    pub chosen: Arc<Mutex<Option<String>>>,
    server: Option<JoinHandle<i32>>,
}

impl Harness {
    pub fn start() -> Self {
        Self::start_with(None)
    }

    pub fn start_with(data: Option<PathBuf>) -> Self {
        let (input, rx) = mpsc::channel();
        let (tx, output) = mpsc::channel();
        let changes = Arc::new(AtomicBool::new(false));
        let chosen = Arc::new(Mutex::new(None));

        let flag = changes.clone();
        let pick = chosen.clone();
        let options = Options {
            watch: Arc::new(move |_: &Path| Box::new(Flag(flag.clone())) as Box<dyn ChangeSource>),
            chooser: Arc::new(move || Ok(pick.lock().unwrap().clone())),
            tick: Duration::from_millis(20),
            data,
        };
        let reader = ChannelReader {
            rx,
            buffer: Vec::new(),
            at: 0,
        };
        let writer = LineWriter {
            tx,
            pending: Vec::new(),
        };
        let server = thread::spawn(move || serve(reader, writer, options));

        Self {
            input: Some(input),
            output,
            seen: Vec::new(),
            views: patch::Views::default(),
            changes,
            chosen,
            server: Some(server),
        }
    }

    pub fn raw(&self, bytes: Vec<u8>) {
        self.input.as_ref().unwrap().send(bytes).unwrap();
    }

    pub fn send(&self, request: Value) {
        let mut line = serde_json::to_vec(&request).unwrap();
        line.push(b'\n');
        self.raw(line);
    }

    pub fn wait(&mut self, what: &str, matches: impl Fn(&Value) -> bool) -> Value {
        let deadline = Instant::now() + WAIT;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let mut reply = self
                .output
                .recv_timeout(left)
                .unwrap_or_else(|_| panic!("timed out waiting for {what}"));
            self.views.absorb(&mut reply);
            self.seen.push(reply.clone());
            if matches(&reply) {
                return reply;
            }
        }
    }

    pub fn render(&mut self, what: &str, matches: impl Fn(&Value) -> bool) -> Value {
        self.wait(what, |reply| {
            reply["t"] == "render" && reply.get("view").is_some() && matches(reply)
        })
    }

    pub fn hello(&mut self) {
        self.send(json!({"t": "hello", "protocol": 1}));
        self.wait("ready", |reply| reply["t"] == "ready");
    }

    pub fn open(&mut self, pane: u64, cols: u16, root: Option<&Path>) {
        self.send(json!({
            "t": "open", "pane": pane, "cols": cols, "rows": 40,
            "saved": null, "root": root.map(|path| path.to_string_lossy().into_owned()),
            "reduceMotion": false,
        }));
    }

    pub fn event(&self, pane: u64, ev: Value) {
        self.send(json!({"t": "event", "pane": pane, "ev": ev}));
    }

    pub fn key(&self, pane: u64, name: &str, text: Option<&str>, meta: bool, shift: bool) {
        self.send(json!({
            "t": "key", "pane": pane,
            "key": {"name": name, "text": text, "ctrl": false, "alt": false, "shift": shift, "meta": meta},
        }));
    }

    pub fn action(&self, pane: u64, act: &str, value: Option<&str>) {
        let mut ev = json!({"ev": "action", "id": "main.x", "act": act});
        if let Some(value) = value {
            ev["value"] = json!(value);
        }
        self.event(pane, ev);
    }

    pub fn connected(&mut self, pane: u64, root: &Path, notes: usize) -> Value {
        self.hello();
        self.open(pane, 160, Some(root));
        self.render("tree", |reply| tree_paths(reply).len() == notes)
    }

    pub fn select_note(&mut self, pane: u64, path: &str) -> Value {
        self.event(
            pane,
            json!({
                "ev": "select", "id": ids::TREE_LIST,
                "item": format!("{}.{}", ids::TREE_LIST, ids::encode_key(path)),
            }),
        );
        let path = path.to_string();
        self.render("note", move |reply| {
            node(reply, &|n| n["k"] == "el" && n["p"]["key"] == "bar").is_some()
                && selected(reply).as_deref() == Some(path.as_str())
        })
    }

    pub fn source_mode(&mut self, pane: u64) -> Value {
        self.event(
            pane,
            json!({"ev": "select", "id": ids::MODE, "item": "source"}),
        );
        self.render("editor", |reply| editor(reply).is_some())
    }

    pub fn edit(&self, pane: u64, id: &str, current: &str, text: &str) {
        let len = current.encode_utf16().count();
        self.event(
            pane,
            json!({
                "ev": "edit", "id": id, "from": len, "to": len, "text": text,
                "cursor": len + text.encode_utf16().count(), "len": len,
            }),
        );
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        self.input.take();
        if let Some(server) = self.server.take() {
            let _ = server.join();
        }
    }
}

pub fn vault(files: &[(&str, &str)]) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap().join("vault");
    for (path, body) in files {
        let file = root.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, body).unwrap();
    }
    std::fs::create_dir_all(&root).unwrap();
    (dir, root)
}
