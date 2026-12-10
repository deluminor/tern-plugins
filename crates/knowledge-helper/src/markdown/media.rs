use super::doc::Doc;
use super::inline::{plain, text_el};
use super::links::{self, embed_note};
use super::{Blob, ImageUse};
use crate::engine::assets::{find_asset, is_image};
use crate::tsp::{self, Node};
use serde_json::{json, Map, Value};

pub(super) struct ImageTarget {
    pub wiki: bool,
    pub dest: String,
}

pub(super) fn image(doc: &mut Doc, target: &ImageTarget, alt: &str) -> Node {
    let (label, width) = split_width(alt, target.wiki);
    let name = target.dest.rsplit('/').next().unwrap_or(&target.dest);
    let label = if label.is_empty() || (target.wiki && label == target.dest) {
        name
    } else {
        label
    };

    if is_external(&target.dest) {
        return links::external(&target.dest, "kn-chip", vec![plain(label)]);
    }
    if let Some(path) = find_asset(doc.input.entries, doc.input.path, &target.dest) {
        return vault_image(doc, &path, width, label);
    }
    if target.wiki && !is_image(&target.dest) {
        return embed_note(doc, &target.dest, label);
    }

    unavailable(label, &target.dest)
}

fn unavailable(label: &str, title: &str) -> Node {
    let missing = text_el(
        "span",
        "kn-image-missing",
        &format!("Image unavailable: {label}"),
    );
    tsp::set(missing, "title", json!(title))
}

pub(super) fn vault_image(doc: &mut Doc, path: &str, width: Option<u32>, alt: &str) -> Node {
    doc.images.push(ImageUse {
        path: path.to_string(),
        width,
        alt: alt.to_string(),
    });

    let blob = match (doc.blobs)(path) {
        Blob::Failed => return unavailable(alt, path),
        Blob::Ready(blob) => Some(blob),
        Blob::Loading => None,
    };
    let mut props = Map::new();
    props.insert("alt".into(), json!(alt));
    props.insert("title".into(), json!(path));
    props.insert(
        "actions".into(),
        json!({ "click": format!("asset={path}") }),
    );
    match (blob, width) {
        (Some(blob), Some(width)) => {
            props.insert("blob".into(), json!(blob.id));
            props.insert("w".into(), json!(width));
            if blob.width > 0 {
                let height = u64::from(blob.height) * u64::from(width) / u64::from(blob.width);
                props.insert("h".into(), json!(height));
            }
        }
        (Some(blob), None) => {
            props.insert("blob".into(), json!(blob.id));
            props.insert("w".into(), json!(blob.width));
            props.insert("h".into(), json!(blob.height));
        }
        (None, Some(width)) => {
            props.insert("w".into(), json!(width));
        }
        (None, None) => {}
    }
    tsp::node("image", Value::Object(props), Vec::new())
}

fn is_external(dest: &str) -> bool {
    dest.starts_with("//")
        || dest.split_once(':').is_some_and(|(scheme, _)| {
            scheme.len() > 1
                && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
                && scheme
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
        })
}

pub(super) fn split_width(alt: &str, wiki: bool) -> (&str, Option<u32>) {
    if wiki {
        if let Some(width) = parse_size(alt) {
            return ("", Some(width));
        }
    }
    match alt.rsplit_once('|') {
        Some((label, size)) => match parse_size(size) {
            Some(width) => (label.trim(), Some(width)),
            None => (alt.trim(), None),
        },
        None => (alt.trim(), None),
    }
}

fn parse_size(size: &str) -> Option<u32> {
    size.split('x')
        .next()
        .and_then(|width| width.trim().parse::<f32>().ok())
        .filter(|width| width.is_finite() && *width >= 1.)
        .map(|width| width.min(4096.) as u32)
}
