use super::super::constants::NOTE_TOO_LARGE;
use super::super::documents::{self, CONFLICT_ON_DISK};
use super::super::{toggle_task, VaultHost};
use super::queries::{connection, masked_read};
use serde_json::{json, Value};
use std::path::Path;

pub enum NoteEdit {
    Replace { body: String, resumed: bool },
    Toggle { ordinal: usize },
}

pub fn edit(host: &VaultHost, path: &str, expected: &str, edit: NoteEdit) -> Result<Value, String> {
    let connection = connection(host)?;
    let mut inner = host.lock()?;
    let note = masked_read(&connection, path)?;
    if matches!(&edit, NoteEdit::Replace { body, resumed: true } if note.body == *body) {
        return Ok(json!({"path":path,"revision":note.revision}));
    }
    if note.revision != expected {
        return Err(CONFLICT_ON_DISK.into());
    }

    let (body, checked) = match edit {
        NoteEdit::Replace { body, .. } => (body, None),
        NoteEdit::Toggle { ordinal } => {
            let body = toggle_task(&note.body, ordinal).ok_or("Knowledge task not found.")?;
            let checked = note
                .body
                .as_bytes()
                .iter()
                .zip(body.as_bytes())
                .find_map(|(previous, current)| (previous != current).then_some(*current == b'x'))
                .ok_or("Knowledge task could not be changed.")?;
            (body, Some(checked))
        }
    };
    let saved =
        documents::save(Path::new(&connection.root), path, &body, expected).map_err(|error| {
            if error.starts_with("CONFLICT:") || error == NOTE_TOO_LARGE {
                error
            } else {
                eprintln!("Agent request could not save a vault note: {error}");
                "Knowledge note could not be saved.".into()
            }
        })?;

    inner.cache.remove(path);
    let mut result = json!({"path":path,"revision":saved.revision});
    if let Some(checked) = checked {
        result["checked"] = json!(checked);
    }
    Ok(result)
}
