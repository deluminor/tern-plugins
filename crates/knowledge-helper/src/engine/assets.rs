use super::constants::{MAX_RASTER_BYTES, MAX_SVG_BYTES};
use super::links::{decode_component, normalize_vault_path};
use super::paths::{self, ReadError};
use super::types::VaultEntry;
use std::path::Path;

const IMAGE_TYPES: [(&str, &str); 9] = [
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("gif", "image/gif"),
    ("webp", "image/webp"),
    ("svg", "image/svg+xml"),
    ("bmp", "image/bmp"),
    ("avif", "image/avif"),
    ("tiff", "image/tiff"),
];

fn image_mime(path: &str) -> Option<&'static str> {
    let (_, extension) = path.rsplit_once('.')?;
    IMAGE_TYPES
        .iter()
        .find(|(known, _)| extension.eq_ignore_ascii_case(known))
        .map(|(_, mime)| *mime)
}

pub fn is_image(path: &str) -> bool {
    image_mime(path).is_some()
}

pub fn read_image(root: &Path, relative: &str) -> Result<(Vec<u8>, &'static str), String> {
    let mime = image_mime(relative).ok_or("Only images can be embedded.")?;
    let destination = paths::resolve(root, relative)?;
    let cap = if mime == "image/svg+xml" {
        MAX_SVG_BYTES
    } else {
        MAX_RASTER_BYTES
    };
    let bytes = paths::read_regular(&destination, cap).map_err(|error| match error {
        ReadError::Io(error) => format!("{relative}: {error}"),
        ReadError::NotRegular => "Image path must be a regular file.".into(),
        ReadError::TooLarge if cap == MAX_SVG_BYTES => "SVG exceeds the 256 KiB limit.".into(),
        ReadError::TooLarge => "Image exceeds the 6 MiB limit.".into(),
    })?;
    Ok((bytes, mime))
}

pub fn find_asset(entries: &[VaultEntry], selected: &str, target: &str) -> Option<String> {
    let target = decode_component(target.split('#').next().unwrap_or(target).trim())?;
    if !is_image(&target) {
        return None;
    }
    let images: Vec<&VaultEntry> = entries
        .iter()
        .filter(|entry| !entry.is_dir && is_image(&entry.path))
        .collect();
    let parent = selected
        .rsplit_once('/')
        .map(|(folder, _)| folder)
        .unwrap_or("");
    let relative = normalize_vault_path(&if parent.is_empty() {
        target.clone()
    } else {
        format!("{parent}/{target}")
    });
    for candidate in [relative, normalize_vault_path(&target)]
        .into_iter()
        .flatten()
    {
        if images.iter().any(|entry| entry.path == candidate) {
            return Some(candidate);
        }
    }
    let name = target.rsplit('/').next().unwrap_or(&target).to_lowercase();
    images
        .into_iter()
        .filter(|entry| entry.name.to_lowercase() == name)
        .min_by_key(|entry| (entry.path.matches('/').count(), entry.path.len()))
        .map(|entry| entry.path.clone())
}
