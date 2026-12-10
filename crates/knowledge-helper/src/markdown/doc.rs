use super::source::{segments, LineMap, Segment};
use super::{blocks, callout, Blob, DocInput, ImageUse};
use crate::tsp::Node;
use std::collections::HashMap;

pub(super) struct Doc<'a> {
    pub input: &'a DocInput<'a>,
    pub blobs: &'a dyn Fn(&str) -> Blob,
    pub images: Vec<ImageUse>,
    ordinals: HashMap<usize, usize>,
    callouts: usize,
}

impl<'a> Doc<'a> {
    pub(super) fn new(
        input: &'a DocInput<'a>,
        blobs: &'a dyn Fn(&str) -> Blob,
        ordinals: HashMap<usize, usize>,
    ) -> Self {
        Self {
            input,
            blobs,
            images: Vec::new(),
            ordinals,
            callouts: 0,
        }
    }

    pub(super) fn render_text(&mut self, text: &str, map: &LineMap) -> Vec<Node> {
        let mut out = Vec::new();
        for segment in segments(text, map) {
            match segment {
                Segment::Markdown { text, lines } => {
                    out.extend(blocks::render(self, &text, &lines));
                }
                Segment::Callout { head, body, lines } => {
                    out.push(callout::render(self, &head, &body, &lines));
                }
            }
        }
        out
    }

    pub(super) fn ordinal(&self, bracket: usize) -> Option<usize> {
        self.ordinals.get(&bracket).copied()
    }

    pub(super) fn tasks(&self) -> usize {
        self.ordinals.len()
    }

    pub(super) fn next_callout(&mut self) -> usize {
        let index = self.callouts;
        self.callouts += 1;
        index
    }

    pub(super) fn callouts(&self) -> usize {
        self.callouts
    }

    pub(super) fn toggled(&self, index: usize) -> bool {
        self.input.toggled_callouts.contains(&index)
    }
}
