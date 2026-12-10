use crate::engine::links::NoteIndex;
use crate::engine::properties::{note_properties, NoteProperty};
use crate::engine::types::VaultEntry;
use crate::tsp::{self, Node};
use std::collections::BTreeSet;

mod blocks;
mod callout;
mod close;
mod doc;
mod inline;
mod links;
mod media;
mod source;
mod tags;

#[cfg(test)]
mod tests;

pub struct DocInput<'a> {
    pub path: &'a str,
    pub body: &'a str,
    pub index: &'a NoteIndex,
    pub entries: &'a [VaultEntry],
    pub toggled_callouts: &'a BTreeSet<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlobRef {
    pub id: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Blob {
    Ready(BlobRef),
    Loading,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageUse {
    pub path: String,
    pub width: Option<u32>,
    pub alt: String,
}

#[derive(Clone, Debug, Default)]
pub struct Rendered {
    pub properties: Vec<NoteProperty>,
    pub blocks: Vec<Node>,
    pub images: Vec<ImageUse>,
    pub tasks: usize,
    pub callouts: usize,
}

pub fn render(input: &DocInput, blobs: &dyn Fn(&str) -> Blob) -> Rendered {
    let (properties, markdown) = note_properties(input.body);
    let mut doc = doc::Doc::new(input, blobs, source::task_ordinals(markdown));

    let blocks = doc
        .render_text(markdown, &source::LineMap::identity())
        .into_iter()
        .enumerate()
        .map(|(index, block)| tsp::keyed(block, &format!("b{index}")))
        .collect();

    Rendered {
        properties,
        blocks,
        tasks: doc.tasks(),
        callouts: doc.callouts(),
        images: doc.images,
    }
}
