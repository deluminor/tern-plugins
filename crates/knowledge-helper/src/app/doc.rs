use super::{App, Env};
use crate::engine::{backlinks, note_index};
use crate::markdown::{self, DocInput};
use std::collections::hash_map::DefaultHasher;
use std::collections::BTreeSet;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

#[derive(PartialEq, Eq)]
pub struct DocKey {
    path: String,
    text: u64,
    snapshot: usize,
    callouts: BTreeSet<usize>,
    images: (usize, usize),
}

impl App {
    pub fn refresh_doc(&mut self, env: &Env) {
        let (Some(path), Some(draft)) = (self.selected.clone(), self.draft()) else {
            self.doc = None;
            self.doc_key = None;
            self.backlinks.clear();
            return;
        };

        let mut hasher = DefaultHasher::new();
        draft.text().hash(&mut hasher);
        let key = DocKey {
            snapshot: env
                .vault
                .snapshot
                .as_ref()
                .map_or(0, |s| Arc::as_ptr(s) as usize),
            text: hasher.finish(),
            callouts: self.callouts.clone(),
            images: self.images.counts(),
            path,
        };
        if self.doc.is_some() && self.doc_key.as_ref() == Some(&key) {
            return;
        }

        let body = draft.text().to_string();
        self.preview_too_large = false;
        let notes = env.vault.notes();
        let index = note_index(notes);
        let input = DocInput {
            path: &key.path,
            body: &body,
            index: &index,
            entries: env.vault.entries(),
            toggled_callouts: &self.callouts,
        };
        let images = &self.images;
        let rendered = markdown::render(&input, &|path| images.lookup(path));
        self.request_images(&rendered.images);
        self.doc = Some(rendered);
        self.backlinks = backlinks(notes, &key.path);
        self.doc_key = Some(key);
    }
}
