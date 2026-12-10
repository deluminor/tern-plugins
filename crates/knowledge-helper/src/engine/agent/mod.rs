mod companion;
mod context;
mod edit;
mod queries;

pub use companion::{disconnected, shape_index, shape_note};
pub use context::{build_card, context_card, context_markdown, ContextCard, ContextSource};
pub use edit::NoteEdit;
pub use queries::{note_matches, NOTE_NOT_FOUND, VAULT_NOT_FOUND};

use super::VaultHost;
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PathParams {
    path: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CompanionWrite {
    path: String,
    body: String,
    if_revision: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Search {
    query: String,
    limit: Option<usize>,
    offset: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Read {
    path: String,
    max_chars: Option<usize>,
    char_offset: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Links {
    path: String,
    limit: Option<usize>,
    offset: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Write {
    path: String,
    body: String,
    expected: String,
    request_id: String,
    #[serde(default)]
    resumed: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Toggle {
    path: String,
    ordinal: usize,
    expected: String,
    request_id: String,
}

pub fn dispatch(host: &VaultHost, method: &str, params: &Value) -> Result<Value, String> {
    match method {
        "vault.index" => companion::index(host),
        "vault.read" => companion::read(host, &parse::<PathParams>(params)?.path),
        "vault.write" => {
            let input: CompanionWrite = parse(params)?;
            let revision = input.if_revision.ok_or("ifRevision is required")?;
            companion::write(host, &input.path, &input.body, &revision)
        }
        "knowledge.search" => {
            let input: Search = parse(params)?;
            queries::search(host, &input.query, input.limit, input.offset)
        }
        "knowledge.read" => {
            let input: Read = parse(params)?;
            queries::read(host, &input.path, input.max_chars, input.char_offset)
        }
        "knowledge.backlinks" | "knowledge.neighbors" => {
            let input: Links = parse(params)?;
            let neighbors = method == "knowledge.neighbors";
            queries::links(host, &input.path, neighbors, input.limit, input.offset)
        }
        "knowledge.write" => {
            let input: Write = parse(params)?;
            require_request_id(&input.request_id)?;
            let change = NoteEdit::Replace {
                body: input.body,
                resumed: input.resumed,
            };
            edit::edit(host, &input.path, &input.expected, change)
        }
        "knowledge.toggle_task" => {
            let input: Toggle = parse(params)?;
            require_request_id(&input.request_id)?;
            let change = NoteEdit::Toggle {
                ordinal: input.ordinal,
            };
            edit::edit(host, &input.path, &input.expected, change)
        }
        "knowledge.context" => {
            let card = context_card(host, &parse::<PathParams>(params)?.path)?;
            serde_json::to_value(card).map_err(|error| error.to_string())
        }
        _ => Err(format!("Unknown agent method: {method}")),
    }
}

fn parse<T: DeserializeOwned>(params: &Value) -> Result<T, String> {
    T::deserialize(params).map_err(|error| format!("Invalid arguments: {error}"))
}

fn require_request_id(id: &str) -> Result<(), String> {
    if id.trim().is_empty() {
        return Err("requestId is required".into());
    }
    Ok(())
}
