use super::super::constants::BODY_MAX;
use super::super::types::{VaultConnection, VaultDocument};
use super::super::VaultHost;
use serde::Serialize;

pub const EMPTY_NOTE: &str = "This note is empty. Add content before sending it to an agent.";
pub const NOTE_TOO_BIG: &str =
    "This note exceeds the 128 KiB context limit. Choose a smaller note.";
pub const NO_REVISION: &str = "This note has no saved revision.";

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextSource {
    pub kind: &'static str,
    pub vault_name: String,
    pub path: String,
    pub revision: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextCard {
    pub id: String,
    pub slug: String,
    pub title: String,
    pub body: String,
    pub file_path: String,
    pub source: ContextSource,
}

pub fn context_card(host: &VaultHost, path: &str) -> Result<ContextCard, String> {
    let connection = host.connection()?;
    let document = host.read(path)?;
    build_card(&connection, document)
}

pub fn build_card(
    connection: &VaultConnection,
    document: VaultDocument,
) -> Result<ContextCard, String> {
    if document.body.trim().is_empty() {
        return Err(EMPTY_NOTE.into());
    }
    if document.body.len() > BODY_MAX {
        return Err(NOTE_TOO_BIG.into());
    }
    if document.revision.is_empty() || document.path.is_empty() {
        return Err(NO_REVISION.into());
    }

    let file_name = document.path.rsplit('/').next().unwrap_or(&document.path);
    let title = strip_markdown_extension(file_name);
    Ok(ContextCard {
        id: format!("knowledge:{}:{}", connection.id, document.path),
        slug: format!("{}/{}", connection.name, document.path),
        title: if title.is_empty() {
            document.path.clone()
        } else {
            title.to_owned()
        },
        file_path: format!(
            "{}/{}",
            connection.root.trim_end_matches(['/', '\\']),
            document.path.trim_start_matches(['/', '\\'])
        ),
        source: ContextSource {
            kind: "knowledge",
            vault_name: connection.name.clone(),
            path: document.path,
            revision: document.revision,
        },
        body: document.body,
    })
}

pub fn context_markdown(card: &ContextCard) -> String {
    let fence = longest_backtick_run(&card.body).max(2) + 1;
    let fence = "`".repeat(fence);
    format!(
        "Knowledge note: {}\nVault: {}\nPath: {}\nFile: {}\nRevision: {}\n\n{fence}markdown\n{}\n{fence}\n",
        card.title,
        card.source.vault_name,
        card.source.path,
        card.file_path,
        card.source.revision,
        card.body.trim_end_matches(['\r', '\n']),
    )
}

fn strip_markdown_extension(name: &str) -> &str {
    let Some((stem, extension)) = name.rsplit_once('.') else {
        return name;
    };
    if extension.eq_ignore_ascii_case("md") || extension.eq_ignore_ascii_case("markdown") {
        stem
    } else {
        name
    }
}

fn longest_backtick_run(text: &str) -> usize {
    let mut longest = 0;
    let mut current = 0;
    for character in text.chars() {
        current = if character == '`' { current + 1 } else { 0 };
        longest = longest.max(current);
    }
    longest
}
