use super::constants::ScanLimits;
use super::documents;
use super::parse::parse_note;
use super::paths;
use super::types::{CachedNote, VaultConnection, VaultEntry, VaultSnapshot};
use std::collections::HashMap;
use std::fs::{DirEntry, Metadata};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Instant;

pub const CANCELLED: &str = "Vault scan cancelled.";
const LIMIT_REACHED: &str = "Scan limit reached; this index is incomplete.";

struct Scan<'a> {
    root: PathBuf,
    limits: &'a ScanLimits,
    snapshot: VaultSnapshot,
    cache: &'a HashMap<String, CachedNote>,
    next_cache: HashMap<String, CachedNote>,
    progress: &'a AtomicU64,
    bytes: u64,
}

impl Scan<'_> {
    fn warn(&mut self, message: String) {
        if self.snapshot.warnings.len() < self.limits.warnings {
            self.snapshot.warnings.push(message);
        }
    }

    fn incomplete(&mut self, message: String) {
        self.warn(message);
        self.snapshot.truncated = true;
    }

    fn directory(&mut self, relative: &Path) -> Option<std::fs::ReadDir> {
        let directory = if relative.as_os_str().is_empty() {
            self.root.clone()
        } else {
            match paths::resolve(&self.root, &paths::vault_relative(relative)) {
                Ok(path) => path,
                Err(error) => {
                    self.incomplete(error);
                    return None;
                }
            }
        };
        match std::fs::read_dir(&directory) {
            Ok(reader) => Some(reader),
            Err(error) => {
                self.incomplete(format!("{}: {error}", relative.display()));
                None
            }
        }
    }

    fn over_limit(&self, started: Instant) -> bool {
        self.snapshot.entries.len() >= self.limits.entries
            || self.bytes >= self.limits.total_bytes
            || started.elapsed() >= self.limits.duration
    }

    fn visit(&mut self, entry: DirEntry, directory: &Path, pending: &mut Vec<PathBuf>) {
        let name = match entry.file_name().into_string() {
            Ok(name) => name,
            Err(name) => {
                if !name.to_string_lossy().starts_with('.') {
                    let shown = directory.join(&name);
                    self.warn(format!("Skipped non-UTF-8 name: {}", shown.display()));
                }
                return;
            }
        };
        if name.starts_with('.') {
            return;
        }
        let path = directory.join(&name);
        let relative = paths::vault_relative(&path);
        let metadata = match std::fs::symlink_metadata(entry.path()) {
            Ok(metadata) => metadata,
            Err(error) => return self.incomplete(format!("{relative}: {error}")),
        };
        if metadata.file_type().is_symlink() {
            return self.warn(format!("Skipped symbolic link: {relative}"));
        }
        if !metadata.is_dir() && !metadata.is_file() {
            return;
        }
        let markdown = metadata.is_file() && paths::is_markdown(&path);
        self.snapshot.entries.push(VaultEntry {
            path: relative.clone(),
            name,
            is_dir: metadata.is_dir(),
            is_markdown: markdown,
        });
        if metadata.is_dir() {
            pending.push(path);
        } else if markdown {
            self.index(relative, &metadata);
        }
    }

    fn index(&mut self, relative: String, metadata: &Metadata) {
        if metadata.len() > self.limits.note_bytes {
            return self.incomplete(format!("Skipped note exceeding 2 MiB: {relative}"));
        }
        let modified = metadata.modified().ok();
        self.bytes += metadata.len();
        let cached = self
            .cache
            .get(&relative)
            .filter(|cached| {
                modified.is_some() && cached.modified == modified && cached.length == metadata.len()
            })
            .cloned();
        let cached = match cached {
            Some(cached) => cached,
            None => match documents::read(&self.root, &relative) {
                Ok(document) => {
                    let (note, warning) = parse_note(&relative, &document.body);
                    CachedNote {
                        modified,
                        length: metadata.len(),
                        note,
                        warning,
                    }
                }
                Err(error) => return self.incomplete(error),
            },
        };
        if let Some(warning) = &cached.warning {
            self.warn(format!("{relative}: {warning}"));
        }
        self.snapshot.notes.push(cached.note.clone());
        self.progress.fetch_add(1, Ordering::Relaxed);
        self.next_cache.insert(relative, cached);
    }

    fn finish(mut self) -> (VaultSnapshot, HashMap<String, CachedNote>) {
        self.snapshot
            .entries
            .sort_by(|left, right| left.path.cmp(&right.path));
        self.snapshot
            .notes
            .sort_by(|left, right| left.path.cmp(&right.path));
        (self.snapshot, self.next_cache)
    }
}

pub fn scan(
    connection: VaultConnection,
    cache: &mut HashMap<String, CachedNote>,
    limits: &ScanLimits,
    cancel: &AtomicBool,
    progress: &AtomicU64,
) -> Result<VaultSnapshot, String> {
    let root = paths::validate_root(Path::new(&connection.root))?;
    let mut scan = Scan {
        root,
        limits,
        snapshot: VaultSnapshot {
            connection,
            entries: Vec::new(),
            notes: Vec::new(),
            warnings: Vec::new(),
            truncated: false,
        },
        cache: &*cache,
        next_cache: HashMap::new(),
        progress,
        bytes: 0,
    };
    let started = Instant::now();
    let mut pending = vec![PathBuf::new()];

    while let Some(directory) = pending.pop() {
        if cancel.load(Ordering::Relaxed) {
            return Err(CANCELLED.into());
        }
        let Some(reader) = scan.directory(&directory) else {
            continue;
        };
        for entry in reader {
            if cancel.load(Ordering::Relaxed) {
                return Err(CANCELLED.into());
            }
            if scan.over_limit(started) {
                scan.incomplete(LIMIT_REACHED.into());
                pending.clear();
                break;
            }
            match entry {
                Ok(entry) => scan.visit(entry, &directory, &mut pending),
                Err(error) => scan.incomplete(format!("Cannot inspect vault entry: {error}")),
            }
        }
    }

    let (snapshot, next_cache) = scan.finish();
    *cache = next_cache;
    Ok(snapshot)
}
