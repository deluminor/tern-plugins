use super::field::{Edit, Outcome};
use super::layout::parse_tab;
use super::tree;
use super::{App, Env, Mode, Pending, Region};
use crate::engine::links::blocked_link;
use crate::protocol::wire::UiEvent;
use crate::view::ids;
use serde_json::json;

impl App {
    pub fn event(&mut self, ev: &UiEvent, env: &Env) -> bool {
        let id = ev.id.as_deref().unwrap_or("");
        match ev.ev.as_str() {
            "edit" => self.edit(id, ev, env),
            "undo" => self.undo_in(id),
            "focus" => self.focus_event(id),
            "select" | "activate" => self.select(id, &ev.item_str(), env),
            "change" if ev.name.as_deref() == Some("task") => {
                match ev.value_str().parse::<usize>() {
                    Ok(ordinal) => self.toggle_task(ordinal, env),
                    Err(_) => self.toast("error", "That task could not be read."),
                }
                true
            }
            "change" if id == ids::BODY => {
                self.set_split(&ev.value);
                false
            }
            "action" => self.action(ev.act.as_deref().unwrap_or(""), &ev.value_str(), env),
            _ => false,
        }
    }

    fn edit(&mut self, id: &str, ev: &UiEvent, env: &Env) -> bool {
        let edit = Edit {
            from: ev.offset(ev.from),
            to: ev.offset(ev.to),
            text: ev.text.as_deref().unwrap_or(""),
            cursor: ev.offset(ev.cursor),
            len: ev.offset(ev.len),
        };
        let outcome = match id {
            ids::SEARCH => {
                let outcome = self.search.apply_edit(&edit);
                if outcome == Outcome::Changed {
                    self.on_search(env);
                }
                outcome
            }
            ids::HERO_ROOT | ids::SWITCH_ROOT => self.hero.apply_edit(&edit),
            ids::EDITOR => self
                .draft_mut()
                .map_or(Outcome::Ignored, |draft| draft.field.apply_edit(&edit)),
            _ => Outcome::Ignored,
        };
        outcome != Outcome::Ignored
    }

    fn undo_in(&mut self, id: &str) -> bool {
        let field = match id {
            ids::SEARCH => Some(&mut self.search),
            ids::HERO_ROOT | ids::SWITCH_ROOT => Some(&mut self.hero),
            ids::EDITOR => self.draft_mut().map(|draft| &mut draft.field),
            _ => None,
        };
        field.is_some_and(|field| field.undo() != Outcome::Ignored)
    }

    fn focus_event(&mut self, id: &str) -> bool {
        match id {
            ids::SEARCH => self.focus_region(Region::Search),
            ids::EDITOR => {
                self.mode = Mode::Source;
                self.focus_region(Region::Note);
            }
            ids::HERO_ROOT | ids::SWITCH_ROOT => self.focus_node(Some(id)),
            _ => return false,
        }
        true
    }

    fn select(&mut self, id: &str, item: &str, env: &Env) -> bool {
        match id {
            ids::TREE_LIST => {
                let key = item.rsplit('.').next().unwrap_or(item);
                let Some(path) = ids::decode_key(key) else {
                    return false;
                };
                self.focus = Region::Tree;
                self.editing = false;
                if tree::folders(env.vault.notes()).contains(&path) {
                    self.tree.toggle(&path);
                } else {
                    self.open_note(&path, env);
                }
                true
            }
            ids::TABS => match parse_tab(item) {
                Some(tab) => {
                    self.tab = tab;
                    self.focus_region(match tab {
                        super::Tab::Tree => Region::Tree,
                        super::Tab::Note => Region::Note,
                        super::Tab::Graph => Region::Graph,
                    });
                    true
                }
                None => false,
            },
            ids::MODE => {
                self.mode = if item == "source" {
                    Mode::Source
                } else {
                    Mode::Preview
                };
                self.focus_region(Region::Note);
                true
            }
            _ => false,
        }
    }

    pub fn on_search(&mut self, env: &Env) {
        self.reproject(env);
    }

    fn action(&mut self, act: &str, value: &str, env: &Env) -> bool {
        if act.starts_with("g.") {
            self.focus = Region::Graph;
            self.graph_action(act, value, env);
            return true;
        }
        match act {
            "open" => self.open_note(value, env),
            "tag" => {
                self.search.set(value.trim_start_matches('#'));
                self.tree.hidden = false;
                self.on_search(env);
            }
            "ext" => match blocked_link(value) {
                Some(reason) => self.toast("error", &reason),
                None => self.effect(json!({"t": "open", "target": value})),
            },
            "asset" => self.open_asset(value, env),
            "callout" => match value.parse::<usize>() {
                Ok(index) if !self.callouts.remove(&index) => {
                    self.callouts.insert(index);
                }
                _ => {}
            },
            "clear" => {
                self.search.set("");
                self.on_search(env);
            }
            "kn.tree" => self.tree.hidden = !self.tree.hidden,
            "kn.folders" => self.tree.toggle_all(env.vault.notes()),
            "kn.rescan" => self.out.cmds.push(super::Cmd::Rescan),
            "kn.switch" => self.request(Pending::Switch, env),
            "kn.disconnect" => self.request(Pending::Disconnect, env),
            "kn.connect" => self.connect(),
            "kn.choose" => self.choose(),
            "kn.confirm" => self.confirm(),
            "kn.cancel" => return self.cancel_overlay(),
            "kn.retry" => self.retry(),
            "kn.save" => self.save_note(env),
            "kn.reload" => self.reload_note(env),
            "kn.close" => {
                self.close_note(env);
            }
            "kn.dismiss" => self.note_error = None,
            "kn.copypath" => self.copy_path(env),
            "kn.context" => self.copy_context(env),
            "kn.openfile" => self.open_in_file_block(env),
            "kn.relations" => self.relations_open = !self.relations_open,
            _ => return false,
        }
        true
    }
}
