use serde::Deserialize;
use serde_json::{json, Value};
use std::io::{self, BufRead};

pub const PROTOCOL: u64 = 1;
pub const MAX_LINE: usize = 8 * 1024 * 1024;

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct KeyInput {
    pub name: String,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub ctrl: bool,
    #[serde(default)]
    pub alt: bool,
    #[serde(default)]
    pub shift: bool,
    #[serde(default)]
    pub meta: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UiEvent {
    pub ev: String,
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub act: Option<String>,
    #[serde(default)]
    pub item: Option<Value>,
    #[serde(default)]
    pub value: Value,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub from: Option<f64>,
    #[serde(default)]
    pub to: Option<f64>,
    #[serde(default)]
    pub cursor: Option<f64>,
    #[serde(default)]
    pub len: Option<f64>,
}

fn scalar(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Number(number)) => match number.as_f64() {
            Some(float) if float.fract() == 0. => format!("{}", float as i64),
            _ => number.to_string(),
        },
        _ => String::new(),
    }
}

impl UiEvent {
    pub fn value_str(&self) -> String {
        scalar(Some(&self.value))
    }

    pub fn item_str(&self) -> String {
        scalar(self.item.as_ref())
    }

    pub fn offset(&self, value: Option<f64>) -> usize {
        value
            .filter(|v| v.is_finite() && *v >= 0.)
            .map_or(0, |v| v as usize)
    }
}

#[derive(Debug, Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum Request {
    Hello {
        protocol: f64,
    },
    Open {
        pane: f64,
        cols: f64,
        rows: f64,
        #[serde(default)]
        saved: Option<Value>,
        #[serde(default)]
        root: Option<String>,
        #[serde(default, rename = "reduceMotion")]
        reduce_motion: Option<bool>,
    },
    Key {
        pane: f64,
        key: KeyInput,
    },
    Event {
        pane: f64,
        ev: UiEvent,
    },
    Resize {
        pane: f64,
        cols: f64,
        rows: f64,
    },
    Close {
        pane: f64,
    },
    Resync {
        pane: f64,
    },
    Prefs {
        #[serde(default, rename = "reduceMotion")]
        reduce_motion: Option<bool>,
    },
    Agent {
        id: String,
        method: String,
        #[serde(default)]
        params: Value,
    },
}

pub fn pane_id(value: f64) -> Option<u64> {
    (value.is_finite() && value >= 0. && value.fract() == 0.).then_some(value as u64)
}

pub fn cells(value: f64) -> u16 {
    if value.is_finite() {
        value.clamp(1., u16::MAX as f64) as u16
    } else {
        1
    }
}

pub fn ready() -> Value {
    json!({"t": "ready", "protocol": PROTOCOL, "version": env!("CARGO_PKG_VERSION")})
}

pub fn log(level: &str, msg: &str) -> Value {
    json!({"t": "log", "level": level, "msg": msg})
}

pub fn agent_reply(id: &str, result: Result<Value, String>) -> Value {
    match result {
        Ok(result) => json!({"t": "agent", "id": id, "result": result}),
        Err(error) => json!({"t": "agent", "id": id, "error": error}),
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Line {
    Text(String),
    TooLong,
}

pub fn read_line(reader: &mut impl BufRead) -> io::Result<Option<Line>> {
    let mut line = Vec::new();
    let mut overflow = false;
    let mut seen = false;

    loop {
        let available = reader.fill_buf()?;
        if available.is_empty() {
            break;
        }
        seen = true;
        let (chunk, done) = match available.iter().position(|byte| *byte == b'\n') {
            Some(end) => (&available[..end], Some(end + 1)),
            None => (available, None),
        };
        if !overflow && line.len() + chunk.len() > MAX_LINE {
            overflow = true;
            line = Vec::new();
        }
        if !overflow {
            line.extend_from_slice(chunk);
        }
        let used = done.unwrap_or(available.len());
        reader.consume(used);
        if done.is_some() {
            break;
        }
    }

    if !seen {
        return Ok(None);
    }
    if overflow {
        return Ok(Some(Line::TooLong));
    }
    if line.last() == Some(&b'\r') {
        line.pop();
    }
    Ok(Some(Line::Text(
        String::from_utf8_lossy(&line).into_owned(),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oversized_line_is_skipped_and_reading_resumes() {
        let mut input = vec![b'x'; MAX_LINE + 1];
        input.extend_from_slice(b"\n{\"t\":\"hello\"}\n");
        let mut reader = io::BufReader::with_capacity(4096, input.as_slice());
        assert_eq!(read_line(&mut reader).unwrap(), Some(Line::TooLong));
        assert_eq!(
            read_line(&mut reader).unwrap(),
            Some(Line::Text("{\"t\":\"hello\"}".into()))
        );
        assert_eq!(read_line(&mut reader).unwrap(), None);
    }

    #[test]
    fn line_of_exactly_the_limit_is_accepted() {
        let mut input = vec![b'y'; MAX_LINE];
        input.push(b'\n');
        let mut reader = io::BufReader::new(input.as_slice());
        assert!(
            matches!(read_line(&mut reader).unwrap(), Some(Line::Text(text)) if text.len() == MAX_LINE)
        );
    }
}
