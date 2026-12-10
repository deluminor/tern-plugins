use crate::engine::VaultNote;
use crate::graph::note_matches;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub path: String,
    pub name: String,
    pub depth: usize,
    pub folder: bool,
    pub open: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TreeState {
    pub expanded: BTreeSet<String>,
    pub hidden: bool,
    pub cursor: Option<String>,
}

#[derive(Default)]
struct Folder<'a> {
    folders: BTreeMap<String, (String, Folder<'a>)>,
    notes: Vec<&'a str>,
}

pub enum Move {
    None,
    Open(String),
}

pub fn ancestors(path: &str) -> Vec<String> {
    path.match_indices('/')
        .map(|(index, _)| path[..index].to_string())
        .collect()
}

fn file_name(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    let lower = name.to_ascii_lowercase();
    [".markdown", ".md"]
        .into_iter()
        .find(|extension| lower.ends_with(extension))
        .map_or(name, |extension| &name[..name.len() - extension.len()])
}

pub fn visible<'a>(notes: &'a [VaultNote], query: &str) -> Vec<&'a VaultNote> {
    let needle = query.trim().to_lowercase();
    notes
        .iter()
        .filter(|note| note_matches(note, &needle))
        .collect()
}

pub fn folders(notes: &[VaultNote]) -> BTreeSet<String> {
    notes
        .iter()
        .flat_map(|note| ancestors(&note.path))
        .collect()
}

pub fn rows(notes: &[&VaultNote], expanded: &BTreeSet<String>, searching: bool) -> Vec<Row> {
    let mut root = Folder::default();
    for note in notes {
        let mut folder = &mut root;
        let mut prefix = String::new();
        let parts: Vec<&str> = note.path.split('/').collect();
        for part in &parts[..parts.len() - 1] {
            if !prefix.is_empty() {
                prefix.push('/');
            }
            prefix.push_str(part);
            folder = &mut folder
                .folders
                .entry(part.to_lowercase() + "\u{0}" + part)
                .or_insert_with(|| (prefix.clone(), Folder::default()))
                .1;
        }
        folder.notes.push(&note.path);
    }

    let mut out = Vec::new();
    flatten(&root, 0, expanded, searching, &mut out);
    out
}

fn flatten(
    folder: &Folder,
    depth: usize,
    expanded: &BTreeSet<String>,
    searching: bool,
    out: &mut Vec<Row>,
) {
    for (path, child) in folder.folders.values() {
        let open = searching || expanded.contains(path);
        out.push(Row {
            name: path.rsplit('/').next().unwrap_or(path).to_string(),
            path: path.clone(),
            depth,
            folder: true,
            open,
        });
        if open {
            flatten(child, depth + 1, expanded, searching, out);
        }
    }

    let mut notes = folder.notes.clone();
    notes.sort_by_key(|path| (file_name(path).to_lowercase(), path.to_string()));
    out.extend(notes.into_iter().map(|path| Row {
        path: path.to_string(),
        name: file_name(path).to_string(),
        depth,
        folder: false,
        open: false,
    }));
}

impl TreeState {
    pub fn reveal(&mut self, path: &str) {
        self.expanded.extend(ancestors(path));
        self.cursor = Some(path.to_string());
    }

    pub fn toggle(&mut self, folder: &str) {
        if !self.expanded.remove(folder) {
            self.expanded.insert(folder.to_string());
        }
        self.cursor = Some(folder.to_string());
    }

    pub fn toggle_all(&mut self, notes: &[VaultNote]) {
        if self.expanded.is_empty() {
            self.expanded = folders(notes);
        } else {
            self.expanded.clear();
        }
    }

    pub fn key(&mut self, name: &str, rows: &[Row]) -> Option<Move> {
        let index = self
            .cursor
            .as_ref()
            .and_then(|cursor| rows.iter().position(|row| &row.path == cursor));
        let Some(index) = index else {
            if !matches!(name, "up" | "down" | "home" | "end" | "right" | "left") {
                return None;
            }
            self.cursor = Some(rows.first()?.path.clone());
            return Some(Move::None);
        };
        let row = &rows[index];

        let target = match name {
            "up" => index.checked_sub(1)?,
            "down" => (index + 1 < rows.len()).then_some(index + 1)?,
            "home" => 0,
            "end" => rows.len() - 1,
            "left" if row.folder && row.open => {
                self.expanded.remove(&row.path);
                return Some(Move::None);
            }
            "left" => {
                let parent = ancestors(&row.path).pop()?;
                rows.iter().position(|other| other.path == parent)?
            }
            "right" if row.folder && !row.open => {
                self.expanded.insert(row.path.clone());
                return Some(Move::None);
            }
            "right" if row.folder => (index + 1 < rows.len()).then_some(index + 1)?,
            "enter" | "space" if row.folder => {
                let path = row.path.clone();
                self.toggle(&path);
                return Some(Move::None);
            }
            "enter" => return Some(Move::Open(row.path.clone())),
            _ => return None,
        };

        self.cursor = Some(rows[target].path.clone());
        Some(Move::None)
    }
}

#[cfg(test)]
mod tests;
