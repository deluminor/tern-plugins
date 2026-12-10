use crate::graph::state::{GraphState, LayoutJob};
use crate::markdown::Rendered;
use drafts::Draft;
use field::Field;
use images::Images;
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use tree::TreeState;
pub use vault::{Conn, Env, VaultState};

pub mod clock;
pub mod connect;
mod doc;
pub mod drafts;
pub mod events;
pub mod field;
pub mod graph;
pub mod images;
pub mod keys;
pub mod layout;
pub mod note;
pub mod tree;
pub mod vault;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Region {
    Tree,
    Note,
    Graph,
    Search,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Preview,
    Source,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Tree,
    Note,
    Graph,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pending {
    Disconnect,
    Switch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overlay {
    Confirm(Pending),
    Switch,
}

pub enum Cmd {
    Connect(String),
    Choose,
    Disconnect,
    Rescan,
    Retry,
    Layout(LayoutJob, Arc<AtomicBool>),
    Image(String),
}

#[derive(Default)]
pub struct Outbox {
    pub frames: Vec<Value>,
    pub effects: Vec<Value>,
    pub blobs: Vec<Value>,
    pub cmds: Vec<Cmd>,
}

pub struct App {
    pub cols: u16,
    pub rows: u16,
    pub search: Field,
    pub hero: Field,
    pub hero_error: Option<String>,
    pub choosing: bool,
    pub tree: TreeState,
    pub selected: Option<String>,
    pub drafts: HashMap<String, Draft>,
    pub note_error: Option<String>,
    pub mode: Mode,
    pub focus: Region,
    pub editing: bool,
    pub tab: Tab,
    pub shares: layout::Shares,
    pub overlay: Option<Overlay>,
    pub callouts: BTreeSet<usize>,
    pub relations_open: bool,
    pub graph: GraphState,
    pub layout_cancel: Option<Arc<AtomicBool>>,
    pub images: Images,
    pub doc: Option<Rendered>,
    pub backlinks: Vec<(String, String)>,
    pub preview_too_large: bool,
    /// Flips on every note change so the note pane swaps its entrance animation and replays it.
    pub entrance: bool,
    doc_key: Option<doc::DocKey>,
    pub out: Outbox,
}

impl App {
    pub fn new(cols: u16, rows: u16) -> Self {
        Self {
            cols,
            rows,
            search: Field::default(),
            hero: Field::default(),
            hero_error: None,
            choosing: false,
            tree: TreeState::default(),
            selected: None,
            drafts: HashMap::new(),
            note_error: None,
            mode: Mode::Preview,
            focus: Region::Tree,
            editing: false,
            tab: Tab::Tree,
            shares: layout::Shares::default(),
            overlay: None,
            callouts: BTreeSet::new(),
            relations_open: false,
            graph: GraphState::new(),
            layout_cancel: None,
            images: Images::default(),
            doc: None,
            backlinks: Vec::new(),
            preview_too_large: false,
            entrance: false,
            doc_key: None,
            out: Outbox::default(),
        }
    }

    pub fn dirty_count(&self) -> usize {
        self.drafts.values().filter(|draft| draft.dirty()).count()
    }

    pub fn draft(&self) -> Option<&Draft> {
        self.drafts.get(self.selected.as_deref()?)
    }

    pub fn draft_mut(&mut self) -> Option<&mut Draft> {
        self.drafts.get_mut(self.selected.as_deref()?)
    }

    pub fn title(&self, vault: &VaultState) -> String {
        match vault.connection() {
            Some(connection) => format!("Knowledge · {}", connection.name),
            None => "Knowledge".into(),
        }
    }

    pub fn status(&self) -> Value {
        match self.dirty_count() {
            0 => json!({}),
            1 => json!({"state": "working", "msg": "1 unsaved note"}),
            count => json!({"state": "working", "msg": format!("{count} unsaved notes")}),
        }
    }

    pub fn reset_vault(&mut self) {
        self.cancel_layout();
        self.selected = None;
        self.drafts.clear();
        self.note_error = None;
        self.tree = TreeState {
            hidden: self.tree.hidden,
            ..TreeState::default()
        };
        self.callouts.clear();
        self.graph = GraphState::new();
        self.images = Images::default();
        self.doc = None;
        self.editing = false;
        if matches!(self.overlay, Some(Overlay::Confirm(_))) {
            self.overlay = None;
        }
    }

    pub fn toast(&mut self, level: &str, text: &str) {
        self.out
            .effects
            .push(json!({"t": "toast", "level": level, "text": text}));
    }

    pub fn effect(&mut self, effect: Value) {
        self.out.effects.push(effect);
    }

    pub fn focus_node(&mut self, id: Option<&str>) {
        self.out.frames.push(json!(["focus", id]));
    }

    pub fn cancel_layout(&mut self) {
        if let Some(cancel) = self.layout_cancel.take() {
            cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }

    pub fn take_out(&mut self) -> Outbox {
        std::mem::take(&mut self.out)
    }
}
