use super::{byte_at, len16, offset_at, Field, Outcome};
use crate::protocol::wire::KeyInput;

impl Field {
    pub fn key(&mut self, key: &KeyInput, multiline: bool) -> Outcome {
        let command = key.meta || key.ctrl;
        match key.name.as_str() {
            "a" if command => {
                self.anchor = Some(0);
                self.cursor = len16(&self.text);
                Outcome::Moved
            }
            "z" if command && key.shift => self.redo(),
            "z" if command => self.undo(),
            "y" if key.ctrl => self.redo(),
            "backspace" => self.delete(false),
            "delete" => self.delete(true),
            "enter" if multiline => self.insert("\n"),
            "tab" if multiline && !key.shift && !command => self.insert("\t"),
            "left" | "right" | "up" | "down" | "home" | "end" => self.motion(key, multiline),
            _ => match key.text.as_deref() {
                Some(text) if !command && !text.is_empty() => {
                    if multiline {
                        self.insert(&text.replace("\r\n", "\n"))
                    } else {
                        self.insert(&text.replace(['\r', '\n'], " "))
                    }
                }
                _ => Outcome::Ignored,
            },
        }
    }

    fn selection(&self) -> Option<(usize, usize)> {
        let anchor = self.anchor?;
        (anchor != self.cursor).then(|| (anchor.min(self.cursor), anchor.max(self.cursor)))
    }

    fn insert(&mut self, text: &str) -> Outcome {
        self.remember();
        let (from, to) = self.selection().unwrap_or((self.cursor, self.cursor));
        let start = byte_at(&self.text, from);
        let end = byte_at(&self.text, to);
        self.text.replace_range(start..end, text);
        self.cursor = from + len16(text);
        self.anchor = None;
        Outcome::Changed
    }

    fn delete(&mut self, forward: bool) -> Outcome {
        if let Some((from, to)) = self.selection() {
            self.remember();
            let start = byte_at(&self.text, from);
            let end = byte_at(&self.text, to);
            self.text.replace_range(start..end, "");
            self.cursor = from;
            self.anchor = None;
            return Outcome::Changed;
        }

        let at = byte_at(&self.text, self.cursor);
        let range = if forward {
            let next = self.text[at..].chars().next().map(char::len_utf8);
            next.map(|width| at..at + width)
        } else {
            let previous = self.text[..at].chars().next_back().map(char::len_utf8);
            previous.map(|width| at - width..at)
        };
        let Some(range) = range else {
            return Outcome::Ignored;
        };

        self.remember();
        self.cursor = offset_at(&self.text, range.start);
        self.text.replace_range(range, "");
        self.anchor = None;
        Outcome::Changed
    }

    fn motion(&mut self, key: &KeyInput, multiline: bool) -> Outcome {
        let byte = byte_at(&self.text, self.cursor);
        let line_start = self.text[..byte].rfind('\n').map_or(0, |index| index + 1);
        let line_end = self.text[byte..]
            .find('\n')
            .map_or(self.text.len(), |index| byte + index);
        let whole = key.meta || key.ctrl;

        let target = match key.name.as_str() {
            "left" if whole => line_start,
            "right" if whole => line_end,
            "left" => self.text[..byte]
                .chars()
                .next_back()
                .map_or(byte, |character| byte - character.len_utf8()),
            "right" => self.text[byte..]
                .chars()
                .next()
                .map_or(byte, |character| byte + character.len_utf8()),
            "home" if whole || !multiline => 0,
            "end" if whole || !multiline => self.text.len(),
            "home" => line_start,
            "end" => line_end,
            "up" | "down" if !multiline => return Outcome::Ignored,
            "up" if line_start == 0 => return Outcome::Ignored,
            "up" => {
                let previous = self.text[..line_start - 1].rfind('\n').map_or(0, |i| i + 1);
                column(&self.text, previous, byte - line_start)
            }
            _ if line_end == self.text.len() => return Outcome::Ignored,
            _ => column(&self.text, line_end + 1, byte - line_start),
        };

        if key.shift {
            self.anchor.get_or_insert(self.cursor);
        } else {
            self.anchor = None;
        }
        self.cursor = offset_at(&self.text, target);
        Outcome::Moved
    }
}

fn column(text: &str, line_start: usize, bytes_in: usize) -> usize {
    let line_end = text[line_start..]
        .find('\n')
        .map_or(text.len(), |index| line_start + index);
    let mut target = (line_start + bytes_in).min(line_end);
    while !text.is_char_boundary(target) {
        target -= 1;
    }
    target
}
