use super::{App, Mode, Region, Tab};
use serde_json::{json, Value};

pub const WIDE_COLS: u16 = 120;

#[derive(Clone, Debug, PartialEq)]
pub struct Shares {
    pub two: Vec<f64>,
    pub three: Vec<f64>,
}

impl Default for Shares {
    fn default() -> Self {
        Self {
            two: vec![0.56, 0.44],
            three: vec![0.22, 0.44, 0.34],
        }
    }
}

fn shares(value: &Value, count: usize) -> Option<Vec<f64>> {
    let list: Vec<f64> = value
        .as_array()?
        .iter()
        .map(Value::as_f64)
        .collect::<Option<_>>()?;
    let valid = list.len() == count && list.iter().all(|share| share.is_finite() && *share > 0.);
    valid.then_some(list)
}

fn tab_name(tab: Tab) -> &'static str {
    match tab {
        Tab::Tree => "tree",
        Tab::Note => "note",
        Tab::Graph => "graph",
    }
}

pub fn parse_tab(name: &str) -> Option<Tab> {
    match name {
        "tree" => Some(Tab::Tree),
        "note" => Some(Tab::Note),
        "graph" => Some(Tab::Graph),
        _ => None,
    }
}

impl App {
    pub fn wide(&self) -> bool {
        self.cols >= WIDE_COLS
    }

    pub fn resize(&mut self, cols: u16, rows: u16) {
        let was_wide = self.wide();
        self.cols = cols;
        self.rows = rows;
        if was_wide && !self.wide() {
            self.tab = match self.focus {
                Region::Graph => Tab::Graph,
                Region::Note => Tab::Note,
                _ if self.selected.is_some() => Tab::Note,
                _ => Tab::Tree,
            };
        }
    }

    pub fn set_split(&mut self, value: &Value) {
        let three = !self.tree.hidden;
        if let Some(list) = shares(value, if three { 3 } else { 2 }) {
            if three {
                self.shares.three = list;
            } else {
                self.shares.two = list;
            }
        }
    }

    pub fn save(&self) -> Value {
        json!({
            "mode": if self.mode == Mode::Source { "source" } else { "preview" },
            "selected": self.selected,
            "expanded": self.tree.expanded,
            "tree": !self.tree.hidden,
            "tab": tab_name(self.tab),
            "search": self.search.text,
            "split": { "two": self.shares.two, "three": self.shares.three },
            "graph": self.graph.save(),
        })
    }

    pub fn restore(&mut self, saved: &Value) {
        if saved.get("mode").and_then(Value::as_str) == Some("source") {
            self.mode = Mode::Source;
        }
        self.selected = saved
            .get("selected")
            .and_then(Value::as_str)
            .map(String::from);
        if let Some(expanded) = saved.get("expanded").and_then(Value::as_array) {
            self.tree.expanded = expanded
                .iter()
                .filter_map(Value::as_str)
                .map(String::from)
                .collect();
        }
        self.tree.hidden = saved.get("tree").and_then(Value::as_bool) == Some(false);
        self.tree.cursor = self.selected.clone();
        if let Some(tab) = saved.get("tab").and_then(Value::as_str).and_then(parse_tab) {
            self.tab = tab;
        }
        if let Some(search) = saved.get("search").and_then(Value::as_str) {
            self.search.set(search);
        }
        if let Some(split) = saved.get("split") {
            if let Some(list) = split.get("two").and_then(|value| shares(value, 2)) {
                self.shares.two = list;
            }
            if let Some(list) = split.get("three").and_then(|value| shares(value, 3)) {
                self.shares.three = list;
            }
        }
        if let Some(graph) = saved.get("graph") {
            self.graph.restore(graph);
        }
    }
}
