mod support;

use knowledge::view::ids;
use serde_json::{json, Value};
use support::*;

fn toast_text(reply: &Value) -> Option<String> {
    effects(reply, "toast")
        .find(|toast| toast["level"] == "error")
        .and_then(|toast| toast["text"].as_str().map(str::to_string))
}

#[test]
fn task_toggle_during_a_conflict_is_refused_without_touching_the_draft() {
    let (_dir, root) = vault(&[("tasks.md", "- [ ] one\n")]);
    let mut h = Harness::start();
    h.connected(1, &root, 1);
    h.select_note(1, "tasks.md");
    h.source_mode(1);
    h.edit(1, ids::EDITOR, "- [ ] one\n", "mine");
    h.render("dirty", |reply| reply["status"]["state"] == "working");
    std::fs::write(root.join("tasks.md"), "- [ ] theirs\n").unwrap();
    h.changes.store(true, std::sync::atomic::Ordering::SeqCst);
    h.render("conflict", |reply| keyed(reply, "conflict").is_some());

    h.event(
        1,
        json!({"ev": "change", "name": "task", "value": "0", "checked": true}),
    );
    let refused = h.wait("refusal", |reply| toast_text(reply).is_some());
    assert_eq!(
        toast_text(&refused).as_deref(),
        Some("Resolve the conflict first: reload from disk or save your draft elsewhere.")
    );
    h.send(json!({"t": "resync", "pane": 1}));
    let after = h.render("resync", |reply| editor(reply).is_some());
    assert_eq!(editor(&after).as_deref(), Some("- [ ] one\nmine"));
    assert_eq!(
        std::fs::read_to_string(root.join("tasks.md")).unwrap(),
        "- [ ] theirs\n"
    );
}

#[test]
fn external_opens_are_limited_to_web_and_mail_links() {
    let (_dir, root) = vault(&[("a.md", "x\n")]);
    let mut h = Harness::start();
    h.connected(1, &root, 1);

    h.action(1, "ext", Some("file:///etc/hosts"));
    let blocked = h.wait("blocked", |reply| toast_text(reply).is_some());
    assert_eq!(
        toast_text(&blocked).as_deref(),
        Some("Link not opened: file links are blocked")
    );
    assert_eq!(effects(&blocked, "open").count(), 0);

    h.action(1, "ext", Some("https://example.com"));
    let opened = h.wait("open", |reply| effects(reply, "open").count() > 0);
    assert_eq!(
        effects(&opened, "open").next().unwrap()["target"],
        "https://example.com"
    );
}

#[test]
fn opening_a_note_in_a_file_block_sends_an_encoded_file_url() {
    let (_dir, root) = vault(&[("my note#1.md", "x\n")]);
    let mut h = Harness::start();
    h.connected(1, &root, 1);
    h.select_note(1, "my note#1.md");

    h.action(1, "kn.openfile", None);
    let opened = h.wait("open", |reply| effects(reply, "open").count() > 0);
    let target = effects(&opened, "open").next().unwrap()["target"].clone();
    assert_eq!(
        target,
        format!("file://{}/my%20note%231.md", root.display())
    );
}
