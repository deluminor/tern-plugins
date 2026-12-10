use super::{App, Cmd};
use crate::markdown::{Blob, BlobRef, ImageUse};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub struct Images {
    pub refs: HashMap<String, BlobRef>,
    pending: HashSet<String>,
    failed: HashSet<String>,
}

impl Images {
    pub fn counts(&self) -> (usize, usize) {
        (self.refs.len(), self.failed.len())
    }

    pub fn lookup(&self, path: &str) -> Blob {
        match self.refs.get(path) {
            Some(blob) => Blob::Ready(blob.clone()),
            None if self.failed.contains(path) => Blob::Failed,
            None => Blob::Loading,
        }
    }

    pub fn forget(&mut self, ids: &[String]) {
        let failed: Vec<String> = self
            .refs
            .iter()
            .filter(|(_, blob)| ids.contains(&blob.id))
            .map(|(path, _)| path.clone())
            .collect();
        for path in failed {
            self.refs.remove(&path);
            self.failed.insert(path);
        }
    }

    fn wanted(&mut self, uses: &[ImageUse]) -> Vec<String> {
        uses.iter()
            .map(|image| image.path.clone())
            .filter(|path| {
                !self.refs.contains_key(path)
                    && !self.failed.contains(path)
                    && self.pending.insert(path.clone())
            })
            .collect()
    }
}

impl App {
    pub fn request_images(&mut self, uses: &[ImageUse]) {
        for path in self.images.wanted(uses) {
            self.out.cmds.push(Cmd::Image(path));
        }
    }

    pub fn image_loaded(&mut self, path: String, result: Result<(Vec<u8>, String), String>) {
        self.images.pending.remove(&path);
        let (bytes, mime) = match result {
            Ok(loaded) => loaded,
            Err(_) => {
                self.images.failed.insert(path);
                return;
            }
        };

        let id = format!("{:x}", Sha256::digest(&bytes));
        let (width, height) = dimensions(&bytes).unwrap_or((0, 0));
        self.out.blobs.push(json!({
            "id": id,
            "mime": mime,
            "data": base64(&bytes),
        }));
        self.images.refs.insert(path, BlobRef { id, width, height });
    }
}

fn be16(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u16::from_be_bytes(bytes.get(at..at + 2)?.try_into().ok()?) as u32)
}

fn le16(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?) as u32)
}

fn be32(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

fn le24(bytes: &[u8], at: usize) -> Option<u32> {
    let part = bytes.get(at..at + 3)?;
    Some(part[0] as u32 | (part[1] as u32) << 8 | (part[2] as u32) << 16)
}

pub fn dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some((be32(bytes, 16)?, be32(bytes, 20)?));
    }
    if bytes.starts_with(b"GIF8") {
        return Some((le16(bytes, 6)?, le16(bytes, 8)?));
    }
    if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        return match bytes.get(12..16)? {
            b"VP8X" => Some((le24(bytes, 24)? + 1, le24(bytes, 27)? + 1)),
            b"VP8L" => {
                let bits = u32::from_le_bytes(bytes.get(21..25)?.try_into().ok()?);
                Some(((bits & 0x3fff) + 1, ((bits >> 14) & 0x3fff) + 1))
            }
            b"VP8 " => Some((le16(bytes, 26)? & 0x3fff, le16(bytes, 28)? & 0x3fff)),
            _ => None,
        };
    }
    if bytes.starts_with(&[0xff, 0xd8]) {
        return jpeg(bytes);
    }
    None
}

fn jpeg(bytes: &[u8]) -> Option<(u32, u32)> {
    let mut at = 2;
    while at + 4 <= bytes.len() {
        if bytes[at] != 0xff {
            return None;
        }
        let marker = bytes[at + 1];
        let length = be16(bytes, at + 2)? as usize;
        if matches!(marker, 0xc0..=0xc3 | 0xc5..=0xc7 | 0xc9..=0xcb | 0xcd..=0xcf) {
            return Some((be16(bytes, at + 7)?, be16(bytes, at + 5)?));
        }
        at += 2 + length;
    }
    None
}

pub fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let triple =
            chunk.iter().fold(0u32, |acc, byte| acc << 8 | *byte as u32) << (8 * (3 - chunk.len()));
        for index in 0..4 {
            if index <= chunk.len() {
                out.push(TABLE[(triple >> (18 - 6 * index) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_pads_partial_chunks() {
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn png_and_gif_sizes_come_from_headers() {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png.extend(640u32.to_be_bytes());
        png.extend(480u32.to_be_bytes());
        assert_eq!(dimensions(&png), Some((640, 480)));

        let gif = [b"GIF89a".as_slice(), &[10, 0, 20, 0]].concat();
        assert_eq!(dimensions(&gif), Some((10, 20)));
        assert_eq!(dimensions(b"<svg/>"), None);
    }
}
