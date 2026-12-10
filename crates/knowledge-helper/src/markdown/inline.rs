use crate::tsp::{self, Node};
use serde_json::json;

pub(super) fn text_el(tag: &str, class: &str, text: &str) -> Node {
    tsp::set(tsp::el(tag, class, Vec::new()), "text", json!(text))
}

pub(super) fn plain(text: &str) -> Node {
    text_el("span", "", text)
}

pub(super) fn line_break() -> Node {
    tsp::el("span", "kn-br", Vec::new())
}

pub(super) fn decorate(text: &str, out: &mut Vec<Node>) {
    for (piece, highlighted) in highlight_pieces(text) {
        if highlighted {
            let mut inner = Vec::new();
            tags(&piece, &mut inner);
            out.push(tsp::el("mark", "kn-mark", inner));
        } else {
            tags(&piece, out);
        }
    }
}

fn tags(text: &str, out: &mut Vec<Node>) {
    for (piece, tag) in tag_pieces(text) {
        if tag {
            let name = &piece[1..];
            let chip = tsp::set(
                text_el("span", "kn-tag", &piece),
                "title",
                json!(format!("Search {piece}")),
            );
            out.push(tsp::on_click(chip, &format!("tag={name}")));
        } else {
            out.push(plain(&piece));
        }
    }
}

fn is_tag_char(character: char) -> bool {
    character.is_alphanumeric() || matches!(character, '_' | '-' | '/')
}

pub(super) fn tag_pieces(text: &str) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = Vec::new();
    let mut plain = String::new();
    let mut chars = text.char_indices().peekable();
    let mut previous: Option<char> = None;

    while let Some((at, character)) = chars.next() {
        let starts = character == '#'
            && previous.is_none_or(|before| before.is_whitespace() || before == '(');
        if starts {
            let tag: String = text[at + 1..]
                .chars()
                .take_while(|c| is_tag_char(*c))
                .collect();
            let tag = tag.trim_end_matches(['/', '-']);
            if tag.chars().any(|c| !c.is_ascii_digit()) {
                if !plain.is_empty() {
                    out.push((std::mem::take(&mut plain), false));
                }
                for _ in 0..tag.chars().count() {
                    chars.next();
                }
                previous = tag.chars().last();
                out.push((format!("#{tag}"), true));
                continue;
            }
        }
        plain.push(character);
        previous = Some(character);
    }

    if !plain.is_empty() {
        out.push((plain, false));
    }
    out
}

pub(super) fn highlight_pieces(text: &str) -> Vec<(String, bool)> {
    let parts: Vec<&str> = text.split("==").collect();
    if parts.len() < 3 {
        return vec![(text.to_string(), false)];
    }

    let closed = if parts.len() % 2 == 1 {
        parts.len()
    } else {
        parts.len() - 1
    };
    let mut out = Vec::new();
    for (index, part) in parts.iter().enumerate() {
        let highlighted = index % 2 == 1 && index < closed;
        let text = if index >= closed {
            format!("=={part}")
        } else {
            part.to_string()
        };
        if !text.is_empty() {
            out.push((text, highlighted));
        }
    }
    out
}
