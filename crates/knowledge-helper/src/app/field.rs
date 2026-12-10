mod keys;

const HISTORY: usize = 200;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Snapshot {
    text: String,
    cursor: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Field {
    pub text: String,
    pub cursor: usize,
    pub anchor: Option<usize>,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Changed,
    Moved,
    Ignored,
}

pub struct Edit<'a> {
    pub from: usize,
    pub to: usize,
    pub text: &'a str,
    pub cursor: usize,
    pub len: usize,
}

pub fn len16(text: &str) -> usize {
    text.encode_utf16().count()
}

fn byte_at(text: &str, offset: usize) -> usize {
    let mut units = 0;
    for (index, character) in text.char_indices() {
        if units >= offset {
            return index;
        }
        units += character.len_utf16();
    }
    text.len()
}

fn offset_at(text: &str, byte: usize) -> usize {
    len16(&text[..byte])
}

impl Field {
    pub fn new(text: &str) -> Self {
        Self {
            text: text.into(),
            cursor: len16(text),
            ..Self::default()
        }
    }

    pub fn set(&mut self, text: &str) {
        *self = Self::new(text);
    }

    pub fn replace_all(&mut self, text: &str) {
        let cursor = self.cursor.min(len16(text));
        self.remember();
        self.text = text.into();
        self.cursor = cursor;
        self.anchor = None;
    }

    pub fn apply_edit(&mut self, edit: &Edit) -> Outcome {
        let total = len16(&self.text);
        if edit.len != total || edit.from > edit.to || edit.to > total {
            return Outcome::Ignored;
        }
        self.anchor = None;
        if edit.from == edit.to && edit.text.is_empty() {
            self.cursor = edit.cursor.min(total);
            return Outcome::Moved;
        }

        self.remember();
        let start = byte_at(&self.text, edit.from);
        let end = byte_at(&self.text, edit.to);
        self.text.replace_range(start..end, edit.text);
        self.cursor = edit.cursor.min(len16(&self.text));
        Outcome::Changed
    }

    pub fn undo(&mut self) -> Outcome {
        self.step(true)
    }

    pub fn redo(&mut self) -> Outcome {
        self.step(false)
    }

    fn remember(&mut self) {
        self.undo.push(Snapshot {
            text: self.text.clone(),
            cursor: self.cursor,
        });
        if self.undo.len() > HISTORY {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    fn step(&mut self, back: bool) -> Outcome {
        let source = if back { &mut self.undo } else { &mut self.redo };
        let Some(snapshot) = source.pop() else {
            return Outcome::Ignored;
        };
        let current = Snapshot {
            text: std::mem::replace(&mut self.text, snapshot.text),
            cursor: self.cursor,
        };
        if back {
            self.redo.push(current);
        } else {
            self.undo.push(current);
        }
        self.cursor = snapshot.cursor.min(len16(&self.text));
        self.anchor = None;
        Outcome::Changed
    }
}

#[cfg(test)]
mod tests;
