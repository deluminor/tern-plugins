use std::time::Duration;

pub const MAX_ENTRIES: usize = 50_000;
pub const MAX_DOCUMENT_BYTES: u64 = 2 * 1024 * 1024;
pub const MAX_SCAN_BYTES: u64 = 128 * 1024 * 1024;
pub const MAX_WARNINGS: usize = 100;
pub const MAX_SCAN_SECONDS: u64 = 30;
pub const MAX_RASTER_BYTES: u64 = 6 * 1024 * 1024;
pub const MAX_SVG_BYTES: u64 = 256 * 1024;
pub const MAX_PATH_CHARS: usize = 4096;
pub const NO_VAULT: &str = "No vault is connected";
pub const NOT_IN_VAULT: &str = "That note is not in the vault";
pub const NOTE_TOO_LARGE: &str = "Note exceeds the 2 MiB limit.";
pub const BODY_MAX: usize = 128 * 1024;
pub const NOTES_MAX: usize = 5_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScanLimits {
    pub entries: usize,
    pub note_bytes: u64,
    pub total_bytes: u64,
    pub duration: Duration,
    pub warnings: usize,
}

impl Default for ScanLimits {
    fn default() -> Self {
        Self {
            entries: MAX_ENTRIES,
            note_bytes: MAX_DOCUMENT_BYTES,
            total_bytes: MAX_SCAN_BYTES,
            duration: Duration::from_secs(MAX_SCAN_SECONDS),
            warnings: MAX_WARNINGS,
        }
    }
}
