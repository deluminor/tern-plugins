use super::drafts::Draft;
use super::{App, Cmd, Env, Tab};
use crate::engine::agent::{context_card, context_markdown};
use crate::engine::links::encode_component;
use crate::engine::paths;
use crate::engine::tasks::toggle_task;
use serde_json::json;
use std::path::{Component, Path};

const CONFLICT: &str = "CONFLICT:";

impl App {
    fn leave_selected(&mut self) {
        if let Some(previous) = self.selected.take() {
            if self
                .drafts
                .get(&previous)
                .is_some_and(|draft| !draft.dirty())
            {
                self.drafts.remove(&previous);
            }
        }
        self.callouts.clear();
        self.note_error = None;
        self.editing = false;
    }

    pub fn select_note(&mut self, path: &str, env: &Env) {
        if self.selected.as_deref() != Some(path) {
            self.leave_selected();
            self.selected = Some(path.to_string());
            self.entrance = !self.entrance;
            self.reproject(env);
        }
        self.tree.reveal(path);
        self.load_note(env);
    }

    /// Unsaved edits stay as a draft (the tree marks them), as when another note is opened.
    pub fn close_note(&mut self, env: &Env) -> bool {
        if self.selected.is_none() {
            return false;
        }
        self.leave_selected();
        self.focus_node(None);
        self.reproject(env);
        true
    }

    pub fn open_note(&mut self, path: &str, env: &Env) {
        self.select_note(path, env);
        if !self.wide() {
            self.tab = Tab::Note;
        }
    }

    pub fn load_note(&mut self, env: &Env) {
        let Some(path) = self.selected.clone() else {
            return;
        };
        match env.host.read(&path) {
            Ok(document) => {
                match self.drafts.get_mut(&path) {
                    Some(draft) => draft.reconcile(&document),
                    None => {
                        self.drafts.insert(path, Draft::from_document(&document));
                    }
                }
                self.note_error = None;
            }
            Err(error) => self.note_error = Some(error),
        }
    }

    pub fn on_snapshot(&mut self, env: &Env) {
        if let Some(path) = self.selected.clone() {
            if !env.vault.has_note(&path) && !self.drafts.get(&path).is_some_and(Draft::dirty) {
                self.drafts.remove(&path);
                self.selected = None;
            }
        }

        let open: Vec<String> = self.drafts.keys().cloned().collect();
        for path in open {
            if let Ok(document) = env.host.read(&path) {
                if let Some(draft) = self.drafts.get_mut(&path) {
                    draft.reconcile(&document);
                }
            }
        }
        if self.selected.is_some() && self.draft().is_none() {
            self.load_note(env);
        }
        self.reproject(env);
    }

    pub fn save_note(&mut self, env: &Env) {
        let Some(path) = self.selected.clone() else {
            return;
        };
        let Some(draft) = self.drafts.get(&path) else {
            return;
        };
        if draft.conflict {
            self.note_error =
                Some("This note changed on disk. Reload from disk before saving.".into());
            return;
        }
        if !draft.edited() {
            return;
        }

        match env.host.save(&path, &draft.body(), &draft.revision) {
            Ok(document) => {
                if let Some(draft) = self.drafts.get_mut(&path) {
                    draft.saved(&document);
                }
                self.note_error = None;
                self.out.cmds.push(Cmd::Rescan);
            }
            Err(error) if error.starts_with(CONFLICT) => {
                if let Some(draft) = self.drafts.get_mut(&path) {
                    draft.conflict = true;
                }
            }
            Err(error) => self.note_error = Some(error),
        }
    }

    pub fn reload_note(&mut self, env: &Env) {
        if let Some(path) = self.selected.clone() {
            self.drafts.remove(&path);
            self.load_note(env);
        }
    }

    pub fn toggle_task(&mut self, ordinal: usize, env: &Env) {
        let Some(draft) = self.draft_mut() else {
            return;
        };
        if draft.conflict {
            self.toast(
                "error",
                "Resolve the conflict first: reload from disk or save your draft elsewhere.",
            );
            return;
        }
        match toggle_task(draft.text(), ordinal) {
            Some(toggled) => {
                draft.field.replace_all(&toggled);
                self.save_note(env);
            }
            None => self.toast("error", "That task is no longer in the note."),
        }
    }

    pub fn copy_path(&mut self, env: &Env) {
        if let Some(path) = self.selected.clone() {
            let text = absolute(env, &path).unwrap_or(path);
            self.effect(json!({"t": "copy", "text": text}));
            self.toast("info", "Path copied");
        }
    }

    pub fn copy_context(&mut self, env: &Env) {
        let Some(path) = self.selected.clone() else {
            return;
        };
        match context_card(env.host, &path) {
            Ok(card) => {
                let text = context_markdown(&card);
                self.effect(json!({"t": "copy", "text": text}));
                self.toast("info", "Context copied");
            }
            Err(error) => self.toast("error", &error),
        }
    }

    pub fn open_in_file_block(&mut self, env: &Env) {
        if let Some(target) = self
            .selected
            .as_deref()
            .and_then(|path| absolute(env, path))
        {
            let target = file_url(Path::new(&target));
            self.effect(json!({"t": "open", "target": target}));
        }
    }

    pub fn open_asset(&mut self, path: &str, env: &Env) {
        let Some(connection) = env.vault.connection() else {
            return;
        };
        match paths::resolve(Path::new(&connection.root), path) {
            Ok(target) => self.effect(json!({"t": "open", "target": file_url(&target)})),
            Err(error) => self.toast("error", &error),
        }
    }
}

fn absolute(env: &Env, path: &str) -> Option<String> {
    let root = &env.vault.connection()?.root;
    Some(Path::new(root).join(path).to_string_lossy().into_owned())
}

fn file_url(path: &Path) -> String {
    let mut url = String::from("file://");
    for component in path.components() {
        if let Component::Normal(name) = component {
            url.push('/');
            url.push_str(&encode_component(&name.to_string_lossy()));
        }
    }
    url
}
