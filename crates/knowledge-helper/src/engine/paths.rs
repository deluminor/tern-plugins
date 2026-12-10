use std::fs::OpenOptions;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

pub fn expand_home(path: &str) -> PathBuf {
    if path == "~" {
        return dirs_home()
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(path));
    }
    let rest = path.strip_prefix("~/").or_else(|| {
        if cfg!(windows) {
            path.strip_prefix("~\\")
        } else {
            None
        }
    });
    if let Some(rest) = rest {
        if let Some(home) = dirs_home() {
            return PathBuf::from(home).join(rest);
        }
    }
    PathBuf::from(path)
}

fn dirs_home() -> Option<String> {
    std::env::var("HOME")
        .ok()
        .filter(|home| !home.is_empty())
        .or_else(|| std::env::var("USERPROFILE").ok())
}

pub fn validate_root(path: &Path) -> Result<PathBuf, String> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|error| error.to_string())?
            .join(path)
    };
    reject_symlinks(&absolute)?;
    let root = absolute
        .canonicalize()
        .map_err(|error| format!("Cannot open vault: {error}"))?;
    if !root.is_dir() {
        return Err("Vault path must be a directory.".into());
    }
    Ok(root)
}

fn reject_symlinks(path: &Path) -> Result<(), String> {
    let mut current = PathBuf::new();
    for component in path.components() {
        if component == Component::ParentDir {
            return Err("Parent traversal is not permitted.".into());
        }
        current.push(component);
        if matches!(component, Component::Prefix(_) | Component::RootDir) {
            continue;
        }
        let metadata = std::fs::symlink_metadata(&current)
            .map_err(|error| format!("{}: {error}", current.display()))?;
        if metadata.file_type().is_symlink() {
            return Err("Symbolic links are not permitted in vault paths.".into());
        }
    }
    Ok(())
}

pub fn resolve(root: &Path, relative: &str) -> Result<PathBuf, String> {
    if relative.is_empty() || relative.contains('\\') {
        return Err("An unambiguous vault-relative path is required.".into());
    }
    let input = Path::new(relative);
    for component in input.components() {
        match component {
            Component::Normal(name) if !name.to_string_lossy().starts_with('.') => {}
            _ => return Err("Path is outside the visible vault.".into()),
        }
    }
    let destination = root.join(input);
    reject_symlinks(&destination)?;
    let canonical = destination
        .canonicalize()
        .map_err(|error| error.to_string())?;
    if !canonical.starts_with(root) {
        return Err("Path is outside the connected vault.".into());
    }
    Ok(canonical)
}

pub fn is_markdown(path: &Path) -> bool {
    path.extension().is_some_and(|extension| {
        extension.eq_ignore_ascii_case("md") || extension.eq_ignore_ascii_case("markdown")
    })
}

pub fn vault_relative(path: &Path) -> String {
    path.components()
        .filter_map(|component| match component {
            Component::Normal(name) => Some(name.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}

#[cfg(target_os = "macos")]
pub(super) const NO_FOLLOW: libc::c_int = libc::O_NOFOLLOW_ANY;
#[cfg(all(unix, not(target_os = "macos")))]
pub(super) const NO_FOLLOW: libc::c_int = libc::O_NOFOLLOW;

#[derive(Debug, PartialEq, Eq)]
pub enum ReadError {
    Io(String),
    NotRegular,
    TooLarge,
}

impl ReadError {
    pub fn describe(self, path: &str, too_large: &str) -> String {
        match self {
            ReadError::Io(error) => format!("{path}: {error}"),
            ReadError::NotRegular => "Note path must be a regular file.".into(),
            ReadError::TooLarge => too_large.into(),
        }
    }
}

pub fn read_regular(path: &Path, cap: u64) -> Result<Vec<u8>, ReadError> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        // O_NONBLOCK keeps a FIFO swapped in after resolve from blocking the open.
        options.custom_flags(NO_FOLLOW | libc::O_NONBLOCK);
    }
    let file = options
        .open(path)
        .map_err(|error| ReadError::Io(error.to_string()))?;
    let metadata = file
        .metadata()
        .map_err(|error| ReadError::Io(error.to_string()))?;
    if !metadata.is_file() {
        return Err(ReadError::NotRegular);
    }
    if metadata.len() > cap {
        return Err(ReadError::TooLarge);
    }

    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    file.take(cap + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| ReadError::Io(error.to_string()))?;
    if bytes.len() as u64 > cap {
        return Err(ReadError::TooLarge);
    }
    Ok(bytes)
}
