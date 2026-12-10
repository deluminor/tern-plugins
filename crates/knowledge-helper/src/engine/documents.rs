use super::constants::{MAX_DOCUMENT_BYTES, NOTE_TOO_LARGE};
use super::paths;
use super::types::VaultDocument;
use sha2::{Digest, Sha256};
use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;

pub const CONFLICT_ON_DISK: &str = "CONFLICT: Note changed on disk. Reload before saving.";
pub const CONFLICT_DURING_SAVE: &str =
    "CONFLICT: Note changed during saving. Reload before saving.";

pub fn revision(body: &[u8]) -> String {
    format!("{:x}", Sha256::digest(body))
}

pub fn to_editor(body: &str) -> (String, bool) {
    if body.contains("\r\n") {
        (body.replace("\r\n", "\n"), true)
    } else {
        (body.to_owned(), false)
    }
}

pub fn from_editor(text: &str, crlf: bool) -> String {
    if !crlf {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len() + text.len() / 32);
    let mut previous = '\0';
    for character in text.chars() {
        if character == '\n' && previous != '\r' {
            out.push('\r');
        }
        out.push(character);
        previous = character;
    }
    out
}

pub fn read(root: &Path, path: &str) -> Result<VaultDocument, String> {
    let destination = paths::resolve(root, path)?;
    if !paths::is_markdown(&destination) {
        return Err("Only Markdown notes can be opened in the editor.".into());
    }
    let bytes = paths::read_regular(&destination, MAX_DOCUMENT_BYTES)
        .map_err(|error| error.describe(path, NOTE_TOO_LARGE))?;
    let revision = revision(&bytes);
    let body = String::from_utf8(bytes).map_err(|_| format!("{path}: note is not UTF-8."))?;
    Ok(VaultDocument {
        path: path.into(),
        body,
        revision,
    })
}

pub fn atomic_write(
    destination: &Path,
    body: &[u8],
    validate: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    let parent = destination
        .parent()
        .ok_or("File has no parent directory.")?;
    let temporary = parent.join(format!(".knowledge-{}.tmp", uuid::Uuid::new_v4()));
    let result = (|| {
        let mut options = OpenOptions::new();
        options.create_new(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.custom_flags(paths::NO_FOLLOW);
        }
        let mut file = options
            .open(&temporary)
            .map_err(|error| format!("Cannot create save file: {error}"))?;
        file.write_all(body).map_err(|error| error.to_string())?;
        file.sync_all().map_err(|error| error.to_string())?;
        if destination.exists() {
            let metadata = std::fs::metadata(destination).map_err(|error| error.to_string())?;
            std::fs::set_permissions(&temporary, metadata.permissions())
                .map_err(|error| error.to_string())?;
        }
        drop(file);
        validate()?;
        // rename(2) still resolves a parent swapped for a symlink after validate; only an
        // fd-relative renameat on the opened parent would close that window.
        std::fs::rename(&temporary, destination)
            .map_err(|error| format!("Cannot replace note: {error}"))?;
        #[cfg(unix)]
        std::fs::File::open(parent)
            .and_then(|directory| directory.sync_all())
            .map_err(|error| format!("Save completed, directory sync failed: {error}"))?;
        Ok(())
    })();
    if result.is_err() && temporary.exists() {
        if let Err(error) = std::fs::remove_file(&temporary) {
            eprintln!("knowledge save cleanup {}: {error}", temporary.display());
        }
    }
    result
}

pub fn unchanged(
    root: &Path,
    path: &str,
    destination: &Path,
    expected: &str,
) -> Result<(), String> {
    let same = paths::resolve(root, path).is_ok_and(|current| current == destination)
        && read(root, path).is_ok_and(|current| current.revision == expected);
    if !same {
        return Err(CONFLICT_DURING_SAVE.into());
    }
    Ok(())
}

pub fn save(root: &Path, path: &str, body: &str, expected: &str) -> Result<VaultDocument, String> {
    save_with(root, path, body, expected, || {})
}

pub(super) fn save_with(
    root: &Path,
    path: &str,
    body: &str,
    expected: &str,
    before_rename: impl FnOnce(),
) -> Result<VaultDocument, String> {
    if body.len() as u64 > MAX_DOCUMENT_BYTES {
        return Err(NOTE_TOO_LARGE.into());
    }
    let current = read(root, path)?;
    if current.revision != expected {
        return Err(CONFLICT_ON_DISK.into());
    }

    let destination = paths::resolve(root, path)?;
    atomic_write(&destination, body.as_bytes(), || {
        before_rename();
        unchanged(root, path, &destination, expected)
    })?;

    Ok(VaultDocument {
        path: path.into(),
        body: body.into(),
        revision: revision(body.as_bytes()),
    })
}
