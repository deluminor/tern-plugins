use super::super::agent::{context_markdown, dispatch, NOTE_NOT_FOUND, VAULT_NOT_FOUND};
use super::super::*;
use super::Fixture;
use serde_json::{json, Value};

fn connected(fixture: &Fixture) -> VaultHost {
    let host = VaultHost::new();
    host.connect_root(&fixture.0.to_string_lossy()).unwrap();
    host
}

fn call(host: &VaultHost, method: &str, params: Value) -> Result<Value, String> {
    dispatch(host, method, &params)
}

fn paths(value: &Value) -> Vec<&str> {
    value["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|note| note["path"].as_str().unwrap())
        .collect()
}

fn vault() -> Fixture {
    let fixture = Fixture::new();
    fixture.write(
        "Hub.md",
        "---\naliases: [Center]\ntags: [core]\n---\n[[Spoke]] [[Missing]]",
    );
    fixture.write("Spoke.md", "[[Hub]]\n- [ ] Task one\n- [ ] Task two\n");
    fixture.write("Other.md", "[[Hub]]");
    fixture.write("Lone.md", "Alone");
    fixture
}

#[test]
fn search_matches_path_title_alias_and_tag_with_paging() {
    let fixture = vault();
    let host = connected(&fixture);
    for query in ["hub", "CENTER", "core"] {
        let found = call(&host, "knowledge.search", json!({ "query": query })).unwrap();
        assert_eq!(paths(&found), ["Hub.md"], "{query}");
    }
    let page = call(&host, "knowledge.search", json!({"query": "", "limit": 3})).unwrap();
    assert_eq!(page["notes"].as_array().unwrap().len(), 3);
    assert_eq!(page["nextOffset"], 3);
    let rest = call(&host, "knowledge.search", json!({"query": "", "offset": 3})).unwrap();
    assert_eq!(rest["nextOffset"], Value::Null);
    assert!(call(&host, "knowledge.search", json!({"query": "", "limit": 0})).is_err());
    assert!(call(&host, "knowledge.search", json!({"query": "", "extra": 1})).is_err());
}

#[test]
fn backlinks_and_neighbors_resolve_links() {
    let fixture = vault();
    let host = connected(&fixture);
    let back = call(&host, "knowledge.backlinks", json!({"path": "Hub.md"})).unwrap();
    assert_eq!(paths(&back), ["Other.md", "Spoke.md"]);
    let near = call(&host, "knowledge.neighbors", json!({"path": "Hub.md"})).unwrap();
    assert_eq!(paths(&near), ["Other.md", "Spoke.md"]);
    let lone = call(&host, "knowledge.neighbors", json!({"path": "Lone.md"})).unwrap();
    assert!(paths(&lone).is_empty());
    assert_eq!(
        call(&host, "knowledge.backlinks", json!({"path": "Nope.md"})).unwrap_err(),
        NOTE_NOT_FOUND
    );
}

#[test]
fn reads_page_by_characters_and_mask_unsafe_paths() {
    let fixture = vault();
    let host = connected(&fixture);
    let read = call(
        &host,
        "knowledge.read",
        json!({"path": "Lone.md", "maxChars": 3}),
    )
    .unwrap();
    assert_eq!(
        (read["body"].as_str(), read["nextCharOffset"].as_u64()),
        (Some("Alo"), Some(3))
    );
    let rest = call(
        &host,
        "knowledge.read",
        json!({"path": "Lone.md", "charOffset": 3}),
    )
    .unwrap();
    assert_eq!(rest["body"], "ne");
    for path in ["../x.md", "/etc/passwd", ".obsidian/a.md", "Lone.txt"] {
        let error = call(&host, "knowledge.read", json!({ "path": path })).unwrap_err();
        assert_eq!(error, NOTE_NOT_FOUND, "{path}");
    }
    let empty = VaultHost::new();
    assert_eq!(
        call(&empty, "knowledge.search", json!({"query": "x"})).unwrap_err(),
        VAULT_NOT_FOUND
    );
}

#[test]
fn writes_check_revisions_and_resumed_retries_are_idempotent() {
    let fixture = vault();
    let host = connected(&fixture);
    let read = call(&host, "knowledge.read", json!({"path": "Lone.md"})).unwrap();
    let revision = read["revision"].as_str().unwrap().to_owned();
    let write = |body: &str, expected: &str, resumed: bool| {
        let params = json!({"path": "Lone.md", "body": body, "expected": expected, "requestId": "r1", "resumed": resumed});
        call(&host, "knowledge.write", params)
    };
    assert!(write("New", "stale", false)
        .unwrap_err()
        .starts_with("CONFLICT:"));
    let saved = write("New", &revision, false).unwrap();
    assert_eq!(write("New", &revision, true).unwrap(), saved);
    assert!(write("New", &revision, false)
        .unwrap_err()
        .starts_with("CONFLICT:"));
    assert_eq!(
        std::fs::read_to_string(fixture.0.join("Lone.md")).unwrap(),
        "New"
    );
    let blank = json!({"path": "Lone.md", "body": "x", "expected": "e", "requestId": " "});
    assert!(call(&host, "knowledge.write", blank).is_err());
}

#[test]
fn toggling_a_task_flips_one_box_at_the_expected_revision() {
    let fixture = vault();
    let host = connected(&fixture);
    let read = call(&host, "knowledge.read", json!({"path": "Spoke.md"})).unwrap();
    let toggle = |ordinal: usize, expected: &str| {
        let params =
            json!({"path": "Spoke.md", "ordinal": ordinal, "expected": expected, "requestId": "t"});
        call(&host, "knowledge.toggle_task", params)
    };
    let revision = read["revision"].as_str().unwrap();
    assert_eq!(
        toggle(9, revision).unwrap_err(),
        "Knowledge task not found."
    );
    let toggled = toggle(1, revision).unwrap();
    assert_eq!(toggled["checked"], true);
    assert!(toggle(1, revision).unwrap_err().starts_with("CONFLICT:"));
    assert_eq!(
        std::fs::read_to_string(fixture.0.join("Spoke.md")).unwrap(),
        "[[Hub]]\n- [ ] Task one\n- [x] Task two\n"
    );
}

#[test]
fn context_cards_carry_the_source_and_enforce_limits() {
    let fixture = vault();
    fixture.write("Empty.md", "  \n");
    fixture.write("Huge.md", &"x".repeat(BODY_MAX + 1));
    let host = connected(&fixture);
    let connection = host.connection().unwrap();
    let card = call(&host, "knowledge.context", json!({"path": "Lone.md"})).unwrap();
    assert_eq!(card["id"], format!("knowledge:{}:Lone.md", connection.id));
    assert_eq!(card["slug"], format!("{}/Lone.md", connection.name));
    assert_eq!(card["title"], "Lone");
    assert_eq!(card["filePath"], format!("{}/Lone.md", connection.root));
    assert_eq!(card["source"]["kind"], "knowledge");
    assert_eq!(card["source"]["revision"], documents::revision(b"Alone"));
    assert_eq!(
        call(&host, "knowledge.context", json!({"path": "Empty.md"})).unwrap_err(),
        "This note is empty. Add content before sending it to an agent."
    );
    assert_eq!(
        call(&host, "knowledge.context", json!({"path": "Huge.md"})).unwrap_err(),
        "This note exceeds the 128 KiB context limit. Choose a smaller note."
    );
}

#[test]
fn context_markdown_fences_bodies_that_contain_fences() {
    let fixture = Fixture::new();
    fixture.write("Code.md", "```rust\nfn main() {}\n```\n");
    let host = connected(&fixture);
    let card = agent::context_card(&host, "Code.md").unwrap();
    let markdown = context_markdown(&card);
    assert!(
        markdown.contains("````markdown\n```rust\nfn main() {}\n```\n````\n"),
        "{markdown}"
    );
    assert!(markdown.contains(&card.file_path));
}
