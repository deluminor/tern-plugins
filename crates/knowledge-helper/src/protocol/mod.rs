use crate::engine::VaultWatcher;
use jobs::Msg;
use serde_json::Value;
use server::Server;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::Duration;
use wire::Line;

mod agents;
pub mod jobs;
mod lifecycle;
pub(crate) mod patch;
mod render;
mod requests;
pub mod server;
pub mod wire;

pub trait ChangeSource: Send {
    fn changed(&self) -> bool;
}

impl ChangeSource for VaultWatcher {
    fn changed(&self) -> bool {
        VaultWatcher::changed(self)
    }
}

pub type WatchFactory = Arc<dyn Fn(&Path) -> Box<dyn ChangeSource> + Send + Sync>;
pub type Chooser = Arc<dyn Fn() -> Result<Option<String>, String> + Send + Sync>;

#[derive(Clone)]
pub struct Options {
    pub watch: WatchFactory,
    pub chooser: Chooser,
    pub tick: Duration,
    pub data: Option<PathBuf>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            watch: Arc::new(|root| Box::new(VaultWatcher::new(root))),
            chooser: Arc::new(choose_folder),
            tick: Duration::from_millis(250),
            data: None,
        }
    }
}

const USER_CANCELED: &str = "-128";

pub fn choose_folder() -> Result<Option<String>, String> {
    let output = Command::new("/usr/bin/osascript")
        .args([
            "-e",
            "POSIX path of (choose folder with prompt \"Choose vault folder\")",
        ])
        .output()
        .map_err(|error| format!("The folder chooser could not start: {error}"))?;
    if output.status.success() {
        let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
        return Ok((!path.is_empty()).then_some(path));
    }

    let message = String::from_utf8_lossy(&output.stderr);
    if message.contains(USER_CANCELED) {
        return Ok(None);
    }
    Err(format!("The folder chooser failed: {}", message.trim()))
}

const DATA_FLAG: &str = "--data";

fn data_dir(mut args: impl Iterator<Item = String>) -> Option<PathBuf> {
    while let Some(arg) = args.next() {
        if arg == DATA_FLAG {
            return args.next().map(PathBuf::from);
        }
    }
    None
}

pub fn run() -> i32 {
    let options = Options {
        data: data_dir(std::env::args().skip(1)),
        ..Options::default()
    };
    serve(io::BufReader::new(io::stdin()), io::stdout(), options)
}

pub fn serve<R, W>(input: R, output: W, options: Options) -> i32
where
    R: BufRead + Send + 'static,
    W: Write + Send + 'static,
{
    let (tx, rx) = mpsc::channel::<Msg>();
    let (out, replies) = mpsc::channel::<Value>();

    let writer = thread::spawn(move || write_loop(output, replies));
    let requests = tx.clone();
    thread::spawn(move || read_loop(input, requests));

    Server::new(out, tx, options).run(rx);
    if writer.join().is_err() {
        return 1;
    }
    0
}

fn read_loop(mut input: impl BufRead, tx: Sender<Msg>) {
    loop {
        let msg = match wire::read_line(&mut input) {
            Ok(None) | Err(_) => Msg::Eof,
            Ok(Some(Line::TooLong)) => Msg::Bad("Request line exceeds the 8 MiB limit.".into()),
            Ok(Some(Line::Text(text))) if text.trim().is_empty() => continue,
            Ok(Some(Line::Text(text))) => match serde_json::from_str(&text) {
                Ok(request) => Msg::Request(Box::new(request)),
                Err(error) => Msg::Bad(format!("Invalid request: {error}")),
            },
        };
        let end = matches!(msg, Msg::Eof);
        if tx.send(msg).is_err() || end {
            return;
        }
    }
}

fn write_loop(output: impl Write, replies: Receiver<Value>) {
    let mut output = io::BufWriter::new(output);
    for reply in replies {
        let written = serde_json::to_writer(&mut output, &reply)
            .map_err(io::Error::from)
            .and_then(|()| output.write_all(b"\n"))
            .and_then(|()| output.flush());
        if written.is_err() {
            return;
        }
    }
}
