use super::callout::{head, CalloutHead};
use pulldown_cmark::{Event, Options, Parser};
use std::collections::HashMap;

pub(super) struct LineMap {
    starts: Vec<(usize, usize)>,
}

impl LineMap {
    pub(super) fn identity() -> Self {
        Self {
            starts: vec![(0, 0)],
        }
    }

    pub(super) fn source(&self, local: usize) -> usize {
        let at = self.starts.partition_point(|(start, _)| *start <= local);
        match at.checked_sub(1).map(|index| self.starts[index]) {
            Some((start, source)) => source + (local - start),
            None => local,
        }
    }
}

pub(super) enum Segment {
    Markdown {
        text: String,
        lines: LineMap,
    },
    Callout {
        head: CalloutHead,
        body: String,
        lines: LineMap,
    },
}

#[derive(Default)]
struct Builder {
    text: String,
    starts: Vec<(usize, usize)>,
}

impl Builder {
    fn push(&mut self, line: &str, source: usize) {
        self.starts.push((self.text.len(), source));
        self.text.push_str(line);
    }

    fn take(&mut self) -> (String, LineMap) {
        let built = std::mem::take(self);
        (
            built.text,
            LineMap {
                starts: built.starts,
            },
        )
    }
}

#[derive(Default)]
struct Fence(Option<(char, usize)>);

impl Fence {
    fn feed(&mut self, line: &str) {
        let Some((marker, count)) = fence(line) else {
            return;
        };
        self.0 = match self.0 {
            None => Some((marker, count)),
            Some((open, length)) if open == marker && count >= length => None,
            other => other,
        };
    }

    fn open(&self) -> bool {
        self.0.is_some()
    }
}

fn fence(line: &str) -> Option<(char, usize)> {
    let trimmed = line.trim_start();
    let marker = trimmed.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let count = trimmed.chars().take_while(|c| *c == marker).count();
    (count >= 3).then_some((marker, count))
}

fn unquote(line: &str) -> Option<(&str, usize)> {
    let trimmed = line.trim_start();
    let rest = trimmed.strip_prefix('>')?;
    let rest = rest.strip_prefix(' ').unwrap_or(rest);
    Some((rest, line.len() - rest.len()))
}

pub(super) fn segments(text: &str, map: &LineMap) -> Vec<Segment> {
    let mut out = Vec::new();
    let mut markdown = Builder::default();
    let mut fence_state = Fence::default();
    let mut lines = lines_with_offsets(text).peekable();

    while let Some((offset, line)) = lines.next() {
        fence_state.feed(line);
        let callout = (!fence_state.open()).then(|| head(line)).flatten();
        let Some(callout) = callout else {
            markdown.push(line, map.source(offset));
            continue;
        };

        if !markdown.text.is_empty() {
            let (text, lines) = markdown.take();
            out.push(Segment::Markdown { text, lines });
        }

        let mut body = Builder::default();
        let mut inner = Fence::default();
        while let Some(&(next_offset, next)) = lines.peek() {
            let Some((quoted, prefix)) = unquote(next) else {
                break;
            };
            if !inner.open() && head(next).is_some() {
                break;
            }
            inner.feed(quoted);
            body.push(quoted, map.source(next_offset + prefix));
            lines.next();
        }
        let (body, lines) = body.take();
        out.push(Segment::Callout {
            head: callout,
            body,
            lines,
        });
    }

    if !markdown.text.is_empty() {
        let (text, lines) = markdown.take();
        out.push(Segment::Markdown { text, lines });
    }
    out
}

fn lines_with_offsets(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.split_inclusive('\n').scan(0, |offset, line| {
        let start = *offset;
        *offset += line.len();
        Some((start, line))
    })
}

pub(super) fn bracket(marker: &str, start: usize) -> Option<usize> {
    marker.find('[').map(|at| start + at)
}

// Must parse exactly as `engine::tasks::toggle_task` does so the ordinal sent back flips the same box.
pub(super) fn task_ordinals(markdown: &str) -> HashMap<usize, usize> {
    let options =
        Options::ENABLE_TASKLISTS | Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH;

    Parser::new_ext(markdown, options)
        .into_offset_iter()
        .filter(|(event, _)| matches!(event, Event::TaskListMarker(_)))
        .filter_map(|(_, range)| bracket(&markdown[range.clone()], range.start))
        .enumerate()
        .map(|(ordinal, position)| (position, ordinal))
        .collect()
}
