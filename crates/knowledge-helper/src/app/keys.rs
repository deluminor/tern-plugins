use super::field::Outcome;
use super::tree::{self, Move};
use super::{App, Env, Mode, Overlay, Region, Tab};
use crate::protocol::wire::KeyInput;
use crate::view::ids;
use serde_json::json;

const ORDER: [Region; 4] = [Region::Tree, Region::Note, Region::Graph, Region::Search];

impl App {
    pub fn key(&mut self, key: &KeyInput, env: &Env) -> bool {
        let command = key.meta || key.ctrl;
        if command && key.name == "s" && self.overlay.is_none() {
            self.save_note(env);
            return true;
        }
        if let Some(Overlay::Confirm(_)) = self.overlay {
            return match key.name.as_str() {
                "enter" => {
                    self.confirm();
                    true
                }
                "escape" => self.cancel_overlay(),
                _ => false,
            };
        }
        if self.hero_visible(env) {
            return self.hero_key(key);
        }

        match self.focus {
            Region::Search => self.search_key(key, env),
            Region::Note if self.editing => self.editor_key(key),
            _ => self.region_key(key, env),
        }
    }

    pub fn focus_region(&mut self, region: Region) {
        self.focus = region;
        self.editing =
            region == Region::Note && self.mode == Mode::Source && self.draft().is_some();
        if !self.wide() {
            match region {
                Region::Tree => self.tab = Tab::Tree,
                Region::Note => self.tab = Tab::Note,
                Region::Graph => self.tab = Tab::Graph,
                Region::Search => {}
            }
        } else if region == Region::Tree {
            self.tree.hidden = false;
        }
        let node = match region {
            Region::Search => Some(ids::SEARCH),
            Region::Note if self.editing => Some(ids::EDITOR),
            _ => None,
        };
        self.focus_node(node);
    }

    fn cycle(&mut self, back: bool) {
        let regions: Vec<Region> = ORDER
            .into_iter()
            .filter(|region| *region != Region::Tree || !self.wide() || !self.tree.hidden)
            .collect();
        let at = regions
            .iter()
            .position(|region| *region == self.focus)
            .unwrap_or(0);
        let next = if back {
            (at + regions.len() - 1) % regions.len()
        } else {
            (at + 1) % regions.len()
        };
        self.focus_region(regions[next]);
    }

    fn escape(&mut self, env: &Env) -> bool {
        if self.overlay.is_some() {
            return self.cancel_overlay();
        }
        if !self.search.text.is_empty() {
            self.search.set("");
            self.on_search(env);
            return true;
        }
        if self.focus == Region::Search {
            self.focus_region(Region::Tree);
            return true;
        }
        self.close_note(env)
    }

    fn hero_key(&mut self, key: &KeyInput) -> bool {
        match key.name.as_str() {
            "enter" => {
                self.connect();
                true
            }
            "escape" => self.cancel_overlay(),
            _ => self.hero.key(key, false) != Outcome::Ignored,
        }
    }

    fn search_key(&mut self, key: &KeyInput, env: &Env) -> bool {
        match key.name.as_str() {
            "escape" => self.escape(env),
            "tab" => {
                self.cycle(key.shift);
                true
            }
            "enter" | "down" => {
                self.focus_region(Region::Tree);
                true
            }
            _ => match self.search.key(key, false) {
                Outcome::Changed => {
                    self.on_search(env);
                    true
                }
                Outcome::Moved => true,
                Outcome::Ignored => false,
            },
        }
    }

    fn editor_key(&mut self, key: &KeyInput) -> bool {
        if key.name == "escape" {
            self.editing = false;
            self.focus_node(None);
            return true;
        }
        self.draft_mut()
            .is_some_and(|draft| draft.field.key(key, true) != Outcome::Ignored)
    }

    fn region_key(&mut self, key: &KeyInput, env: &Env) -> bool {
        match key.name.as_str() {
            "tab" => {
                self.cycle(key.shift);
                return true;
            }
            "escape" => return self.escape(env),
            "/" if !key.meta && !key.ctrl => {
                self.focus_region(Region::Search);
                return true;
            }
            _ => {}
        }

        match self.focus {
            Region::Tree => self.tree_key(&key.name, env),
            Region::Graph => self.graph_key(&key.name, env),
            Region::Note => self.note_key(&key.name),
            Region::Search => false,
        }
    }

    fn tree_key(&mut self, name: &str, env: &Env) -> bool {
        let visible = tree::visible(env.vault.notes(), &self.search.text);
        let searching = !self.search.text.trim().is_empty();
        let rows = tree::rows(&visible, &self.tree.expanded, searching);
        match self.tree.key(name, &rows) {
            Some(Move::Open(path)) => {
                self.open_note(&path, env);
                true
            }
            Some(Move::None) => true,
            None => false,
        }
    }

    fn note_key(&mut self, name: &str) -> bool {
        let step = match name {
            "up" => "line-up",
            "down" => "line-down",
            "page_up" => "page-up",
            "page_down" | "space" => "page-down",
            "home" => "start",
            "end" => "end",
            "enter" if self.draft().is_some() => {
                self.mode = Mode::Source;
                self.focus_region(Region::Note);
                return true;
            }
            _ => return false,
        };
        if self.mode == Mode::Preview && self.draft().is_some() {
            self.out.frames.push(json!(["scroll", ids::PREVIEW, step]));
        }
        false
    }
}
