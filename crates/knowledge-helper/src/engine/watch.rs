use super::constants::MAX_ENTRIES;
use notify::event::EventKind;
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub const DEBOUNCE: Duration = Duration::from_millis(300);
pub const POLL_INTERVAL: Duration = Duration::from_secs(30);

pub struct VaultWatcher {
    pending: Arc<Mutex<Option<Instant>>>,
    backend: Backend,
}

enum Backend {
    Events {
        _watcher: RecommendedWatcher,
    },
    Poll {
        stop: Option<Sender<()>>,
        thread: Option<JoinHandle<()>>,
    },
}

impl VaultWatcher {
    pub fn new(root: &Path) -> Self {
        let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
        Self::events(&root).unwrap_or_else(|error| {
            eprintln!("knowledge watcher unavailable, polling instead: {error}");
            Self::poll(&root, POLL_INTERVAL)
        })
    }

    pub fn poll(root: &Path, interval: Duration) -> Self {
        let pending = Arc::new(Mutex::new(None));
        let (stop, stopped) = mpsc::channel::<()>();
        let root = root.to_path_buf();
        let marker = pending.clone();
        let thread = std::thread::spawn(move || {
            let mut last = fingerprint(&root);
            while let Err(RecvTimeoutError::Timeout) = stopped.recv_timeout(interval) {
                let next = fingerprint(&root);
                if next != last {
                    last = next;
                    mark(&marker);
                }
            }
        });
        Self {
            pending,
            backend: Backend::Poll {
                stop: Some(stop),
                thread: Some(thread),
            },
        }
    }

    #[cfg(test)]
    pub(crate) fn is_polling(&self) -> bool {
        matches!(self.backend, Backend::Poll { .. })
    }

    pub fn changed(&self) -> bool {
        let Ok(mut pending) = self.pending.lock() else {
            return true;
        };
        let settled = matches!(*pending, Some(at) if at.elapsed() >= self.debounce());
        if settled {
            *pending = None;
        }
        settled
    }

    fn debounce(&self) -> Duration {
        match self.backend {
            Backend::Events { .. } => DEBOUNCE,
            Backend::Poll { .. } => Duration::ZERO,
        }
    }

    fn events(root: &Path) -> notify::Result<Self> {
        let pending = Arc::new(Mutex::new(None));
        let marker = pending.clone();
        let base = root.to_path_buf();
        let mut watcher = notify::recommended_watcher(move |event: notify::Result<Event>| {
            let relevant = match event {
                Ok(event) => relevant(&base, &event),
                Err(_) => true,
            };
            if relevant {
                mark(&marker);
            }
        })?;
        watcher.watch(root, RecursiveMode::Recursive)?;
        Ok(Self {
            pending,
            backend: Backend::Events { _watcher: watcher },
        })
    }
}

impl Drop for VaultWatcher {
    fn drop(&mut self) {
        if let Backend::Poll { stop, thread } = &mut self.backend {
            drop(stop.take());
            if let Some(thread) = thread.take() {
                if thread.join().is_err() {
                    eprintln!("knowledge poll watcher panicked");
                }
            }
        }
    }
}

fn mark(pending: &Mutex<Option<Instant>>) {
    if let Ok(mut pending) = pending.lock() {
        *pending = Some(Instant::now());
    }
}

fn relevant(root: &Path, event: &Event) -> bool {
    if matches!(event.kind, EventKind::Access(_)) {
        return false;
    }
    event.need_rescan() || event.paths.iter().any(|path| visible(root, path))
}

fn visible(root: &Path, path: &Path) -> bool {
    let Ok(relative) = path.strip_prefix(root) else {
        return false;
    };
    relative.components().all(|component| match component {
        Component::Normal(name) => !name.to_string_lossy().starts_with('.'),
        _ => false,
    }) && relative.components().next().is_some()
}

fn fingerprint(root: &Path) -> u64 {
    let mut total = 0u64;
    let mut seen = 0usize;
    let mut pending = vec![PathBuf::new()];
    while let Some(relative) = pending.pop() {
        let Ok(reader) = std::fs::read_dir(root.join(&relative)) else {
            continue;
        };
        for entry in reader.flatten() {
            let name = entry.file_name();
            if name.to_string_lossy().starts_with('.') {
                continue;
            }
            let Ok(metadata) = entry.metadata() else {
                continue;
            };
            let path = relative.join(&name);
            let mut hasher = DefaultHasher::new();
            path.hash(&mut hasher);
            metadata.len().hash(&mut hasher);
            metadata.modified().ok().hash(&mut hasher);
            // Order-independent combination: read_dir order is unspecified.
            total = total.wrapping_add(hasher.finish());
            seen += 1;
            if seen >= MAX_ENTRIES {
                return total;
            }
            if metadata.is_dir() {
                pending.push(path);
            }
        }
    }
    total
}
