use super::super::constants::{
    BODY_MAX, MAX_DOCUMENT_BYTES, MAX_PATH_CHARS, NOTES_MAX, NOT_IN_VAULT,
};
use super::super::links::{self, note_index, resolve_vault_link, LinkResolution};
use super::super::types::{ConnectionState, VaultDocument, VaultNote, VaultSnapshot};
use super::super::VaultHost;
use serde_json::{json, Value};

pub fn disconnected() -> Value {
    json!({"connected": false})
}

pub fn shape_index(snapshot: &VaultSnapshot) -> Value {
    let mut notes = snapshot.notes.clone();
    notes.sort_by(|left, right| left.path.cmp(&right.path));
    let truncated = snapshot.truncated || notes.len() > NOTES_MAX;
    notes.truncate(NOTES_MAX);
    let index = note_index(&notes);
    json!({
        "connected": true,
        "name": snapshot.connection.name,
        "notes": notes.iter().map(|note| json!({
            "path": note.path,
            "title": note.title,
            "tags": note.tags,
            "aliases": note.aliases,
            "links": resolved_links(&index, note),
        })).collect::<Vec<_>>(),
        "truncated": truncated,
    })
}

pub fn shape_note(
    snapshot: &VaultSnapshot,
    path: &str,
    document: &VaultDocument,
) -> Result<Value, String> {
    let Some(note) = snapshot.notes.iter().find(|note| note.path == path) else {
        return Err(NOT_IN_VAULT.into());
    };
    let index = note_index(&snapshot.notes);
    let (body, truncated) = truncate_body(&document.body);
    Ok(json!({
        "path": path,
        "title": note.title,
        "tags": note.tags,
        "body": body,
        "truncated": truncated,
        "revision": document.revision,
        "links": resolved_links(&index, note),
        "backlinks": links::backlinks(&snapshot.notes, path)
            .into_iter()
            .map(|(path, title)| json!({"path": path, "title": title}))
            .collect::<Vec<_>>(),
    }))
}

pub fn index(host: &VaultHost) -> Result<Value, String> {
    if !matches!(host.state()?, ConnectionState::Ready(_)) {
        return Ok(disconnected());
    }
    Ok(shape_index(&host.scan()?))
}

pub fn read(host: &VaultHost, path: &str) -> Result<Value, String> {
    let snapshot = listed(host, path)?;
    let document = host.read(path)?;
    shape_note(&snapshot, path, &document)
}

pub fn write(host: &VaultHost, path: &str, body: &str, if_revision: &str) -> Result<Value, String> {
    if body.len() as u64 > MAX_DOCUMENT_BYTES {
        return Err("Note exceeds the 2 MiB limit".into());
    }
    if if_revision.is_empty() {
        return Err("ifRevision is required".into());
    }
    listed(host, path)?;
    host.save(path, body, if_revision)?;
    read(host, path)
}

fn listed(host: &VaultHost, path: &str) -> Result<VaultSnapshot, String> {
    if path.is_empty() || path.chars().count() > MAX_PATH_CHARS {
        return Err("path is required".into());
    }
    host.connection()?;
    let snapshot = host.scan()?;
    if !snapshot.notes.iter().any(|note| note.path == path) {
        return Err(NOT_IN_VAULT.into());
    }
    Ok(snapshot)
}

fn resolved_links(index: &links::NoteIndex, note: &VaultNote) -> Vec<Value> {
    note.links
        .iter()
        .filter_map(|link| match resolve_vault_link(index, &note.path, link) {
            LinkResolution::Resolved { path } => Some(json!({"target": link.target, "path": path})),
            _ => None,
        })
        .collect()
}

fn truncate_body(body: &str) -> (String, bool) {
    if body.len() <= BODY_MAX {
        return (body.to_string(), false);
    }
    let mut end = BODY_MAX;
    while !body.is_char_boundary(end) {
        end -= 1;
    }
    (format!("{}\n\n…", &body[..end]), true)
}
