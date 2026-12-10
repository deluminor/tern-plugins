use super::super::links::{self, LinkResolution};
use super::super::types::{VaultConnection, VaultDocument, VaultNote, VaultSnapshot};
use super::super::{documents, VaultHost};
use serde_json::{json, Value};
use std::path::Path;

pub const VAULT_NOT_FOUND: &str = "Vault not found.";
pub const NOTE_NOT_FOUND: &str = "Knowledge note not found.";
const LIST_LIMIT: usize = 30;
const TEXT_LIMIT: usize = 6000;

pub fn note_matches(note: &VaultNote, needle: &str) -> bool {
    needle.is_empty()
        || [&note.path, &note.title]
            .into_iter()
            .chain(&note.aliases)
            .chain(&note.tags)
            .any(|text| text.to_lowercase().contains(needle))
}

pub fn search(
    host: &VaultHost,
    query: &str,
    limit: Option<usize>,
    offset: Option<usize>,
) -> Result<Value, String> {
    let snapshot = snapshot(host)?;
    let needle = query.trim().to_lowercase();
    let matches = snapshot
        .notes
        .iter()
        .filter(|note| note_matches(note, &needle))
        .map(|note| json!({"path":note.path,"title":note.title,"tags":note.tags,"aliases":note.aliases}));
    page("notes", matches, limit, offset)
}

pub fn read(
    host: &VaultHost,
    path: &str,
    max_chars: Option<usize>,
    char_offset: Option<usize>,
) -> Result<Value, String> {
    let note = masked_read(&connection(host)?, path)?;
    let (body, next) = text(&note.body, max_chars, char_offset)?;
    Ok(json!({"path":note.path,"revision":note.revision,"body":body,"nextCharOffset":next}))
}

pub fn links(
    host: &VaultHost,
    path: &str,
    neighbors: bool,
    limit: Option<usize>,
    offset: Option<usize>,
) -> Result<Value, String> {
    let snapshot = snapshot(host)?;
    let notes = &snapshot.notes;
    let note = notes
        .iter()
        .find(|note| note.path == path)
        .ok_or(NOTE_NOT_FOUND)?;

    let mut found = links::backlinks(notes, &note.path);
    if neighbors {
        let index = links::note_index(notes);
        found.extend(note.links.iter().filter_map(|link| {
            let LinkResolution::Resolved { path } =
                links::resolve_vault_link(&index, &note.path, link)
            else {
                return None;
            };
            let target = notes.iter().find(|note| note.path == path)?;
            Some((path, target.title.clone()))
        }));
        found.retain(|(path, _)| path != &note.path);
    }
    found.sort_unstable();
    found.dedup();

    page(
        "notes",
        found
            .into_iter()
            .map(|(path, title)| json!({"path":path,"title":title})),
        limit,
        offset,
    )
}

pub(super) fn connection(host: &VaultHost) -> Result<VaultConnection, String> {
    host.connection().map_err(|_| VAULT_NOT_FOUND.into())
}

pub(super) fn masked_read(
    connection: &VaultConnection,
    path: &str,
) -> Result<VaultDocument, String> {
    documents::read(Path::new(&connection.root), path).map_err(|_| NOTE_NOT_FOUND.into())
}

fn snapshot(host: &VaultHost) -> Result<VaultSnapshot, String> {
    let connection = connection(host)?;
    let snapshot = host.scan()?;
    if snapshot.connection.id != connection.id {
        return Err(VAULT_NOT_FOUND.into());
    }
    Ok(snapshot)
}

fn page(
    field: &str,
    items: impl Iterator<Item = Value>,
    limit: Option<usize>,
    offset: Option<usize>,
) -> Result<Value, String> {
    let limit = limit.unwrap_or(LIST_LIMIT);
    if !(1..=100).contains(&limit) {
        return Err("List limit must be between 1 and 100.".into());
    }
    let offset = offset.unwrap_or_default();
    let mut items = items.skip(offset);
    let page: Vec<_> = items.by_ref().take(limit).collect();
    let next = items.next().map(|_| offset + page.len());
    Ok(json!({field: page, "nextOffset": next}))
}

fn text(
    body: &str,
    limit: Option<usize>,
    offset: Option<usize>,
) -> Result<(String, Option<usize>), String> {
    let limit = limit.unwrap_or(TEXT_LIMIT);
    if !(1..=TEXT_LIMIT).contains(&limit) {
        return Err("Text limit must be between 1 and 6000.".into());
    }
    let offset = offset.unwrap_or_default();
    let total = body.chars().count();
    if offset > total {
        return Err("Character offset exceeds content length.".into());
    }
    let page = body.chars().skip(offset).take(limit).collect();
    let next = (offset + limit < total).then_some(offset + limit);
    Ok((page, next))
}
