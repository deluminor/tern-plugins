use super::constants::{ScanLimits, NO_VAULT};
use super::types::{CachedNote, ConnectionState, VaultConnection, VaultDocument, VaultSnapshot};
use super::{documents, paths, scan};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

#[derive(Clone)]
pub struct VaultHost {
    inner: Arc<Mutex<Inner>>,
    progress: Arc<AtomicU64>,
    limits: ScanLimits,
}

pub(super) struct Inner {
    pub(super) state: ConnectionState,
    pub(super) cache: HashMap<String, CachedNote>,
    cancel: Arc<AtomicBool>,
}

impl Default for VaultHost {
    fn default() -> Self {
        Self::new()
    }
}

impl VaultHost {
    pub fn new() -> Self {
        Self::with_limits(ScanLimits::default())
    }

    pub fn with_limits(limits: ScanLimits) -> Self {
        Self {
            inner: Arc::new(Mutex::new(Inner {
                state: ConnectionState::Empty,
                cache: HashMap::new(),
                cancel: Arc::new(AtomicBool::new(false)),
            })),
            progress: Arc::new(AtomicU64::new(0)),
            limits,
        }
    }

    pub fn scan_progress(&self) -> u64 {
        self.progress.load(Ordering::Relaxed)
    }

    pub fn state(&self) -> Result<ConnectionState, String> {
        Ok(self.lock()?.state.clone())
    }

    pub fn load_root(&self, saved: Option<&str>) -> Result<ConnectionState, String> {
        let state = match saved {
            None => ConnectionState::Empty,
            Some(saved) => match paths::validate_root(Path::new(saved)) {
                Ok(root) => ConnectionState::Ready(Self::connection_for(&root)),
                Err(reason) => ConnectionState::Broken(reason),
            },
        };
        self.replace_state(state.clone())?;
        Ok(state)
    }

    pub fn connect_root(&self, path: &str) -> Result<VaultConnection, String> {
        let root = paths::validate_root(&paths::expand_home(path))?;
        let connection = Self::connection_for(&root);
        self.replace_state(ConnectionState::Ready(connection.clone()))?;
        Ok(connection)
    }

    pub fn disconnect(&self) -> Result<(), String> {
        self.replace_state(ConnectionState::Empty)
    }

    pub fn cancel(&self) -> Result<(), String> {
        self.lock()?.cancel.store(true, Ordering::Relaxed);
        Ok(())
    }

    pub fn scan(&self) -> Result<VaultSnapshot, String> {
        let (connection, mut cache, cancel) = {
            let mut inner = self.lock()?;
            let connection = match &inner.state {
                ConnectionState::Ready(connection) => connection.clone(),
                _ => return Err(NO_VAULT.into()),
            };
            inner.cancel = Arc::new(AtomicBool::new(false));
            let cancel = inner.cancel.clone();
            (connection, std::mem::take(&mut inner.cache), cancel)
        };
        self.progress.store(0, Ordering::Relaxed);

        let id = connection.id.clone();
        let result = scan::scan(
            connection,
            &mut cache,
            &self.limits,
            &cancel,
            &self.progress,
        );

        let mut inner = self.lock()?;
        if matches!(&inner.state, ConnectionState::Ready(current) if current.id == id) {
            inner.cache = cache;
        }
        result
    }

    pub fn read(&self, path: &str) -> Result<VaultDocument, String> {
        documents::read(&self.root()?, path)
    }

    pub fn save(&self, path: &str, body: &str, expected: &str) -> Result<VaultDocument, String> {
        let document = documents::save(&self.root()?, path, body, expected)?;
        self.lock()?.cache.remove(path);
        Ok(document)
    }

    pub fn connection(&self) -> Result<VaultConnection, String> {
        match self.state()? {
            ConnectionState::Ready(connection) => Ok(connection),
            ConnectionState::Broken(reason) => Err(reason),
            ConnectionState::Empty => Err(NO_VAULT.into()),
        }
    }

    pub fn root(&self) -> Result<PathBuf, String> {
        self.connection()
            .map(|connection| PathBuf::from(connection.root))
    }

    pub(super) fn lock(&self) -> Result<MutexGuard<'_, Inner>, String> {
        self.inner
            .lock()
            .map_err(|_| "Vault state is unavailable.".into())
    }

    fn connection_for(root: &Path) -> VaultConnection {
        VaultConnection {
            id: uuid::Uuid::new_v4().to_string(),
            root: root.to_string_lossy().into_owned(),
            name: root
                .file_name()
                .unwrap_or(root.as_os_str())
                .to_string_lossy()
                .into_owned(),
        }
    }

    fn replace_state(&self, state: ConnectionState) -> Result<(), String> {
        let mut inner = self.lock()?;
        inner.cancel.store(true, Ordering::Relaxed);
        inner.cache.clear();
        inner.state = state;
        Ok(())
    }
}
