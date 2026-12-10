pub mod agent;
pub mod assets;
pub mod constants;
pub mod documents;
mod host;
pub mod links;
pub mod parse;
pub mod paths;
pub mod properties;
pub mod scan;
pub mod tasks;
pub mod types;
pub mod watch;

pub use assets::{find_asset, is_image, read_image};
pub use constants::{ScanLimits, BODY_MAX, NOTES_MAX, NOT_IN_VAULT, NO_VAULT};
pub use host::VaultHost;
pub use links::{backlinks, decode_component, note_index, resolve_vault_link, LinkResolution};
pub use properties::{note_properties, NoteProperty};
pub use tasks::toggle_task;
pub use types::{
    ConnectionState, VaultConnection, VaultDocument, VaultEntry, VaultLink, VaultNote,
    VaultSnapshot,
};
pub use watch::VaultWatcher;

#[cfg(test)]
mod tests;
