mod support;

use knowledge::view::ids;
use serde_json::json;
use support::*;

#[test]
fn hero_connects_scans_and_lists_the_vault() {
    let (_dir, root) = vault(&[("a.md", "# A"), ("dir/b.md", "# B")]);
    let mut h = Harness::start();
    h.hello();
    h.open(1, 160, None);
    h.render("hero", |reply| keyed(reply, "root").is_some());

    h.edit(1, ids::HERO_ROOT, "", root.to_str().unwrap());
    h.action(1, "kn.connect", None);
    let connected = h.wait("kv root", |reply| effects(reply, "kv").next().is_some());
    let kv = effects(&connected, "kv").next().unwrap();
    assert_eq!(kv["key"], "root");
    assert_eq!(kv["value"], root.to_str().unwrap());

    let listed = h.render("tree", |reply| !tree_paths(reply).is_empty());
    assert_eq!(tree_paths(&listed), ["dir", "a.md"]);
    assert!(listed["title"].as_str().unwrap().ends_with("vault"));
}

#[test]
fn chooser_cancel_changes_nothing_and_a_pick_connects() {
    let (_dir, root) = vault(&[("a.md", "# A")]);
    let mut h = Harness::start();
    h.hello();
    h.open(1, 160, None);
    h.render("hero", |reply| keyed(reply, "root").is_some());

    h.action(1, "kn.choose", None);
    h.render("chooser closed", |reply| {
        keyed(reply, "root").is_some() && effects(reply, "kv").next().is_none()
    });

    *h.chosen.lock().unwrap() = Some(root.to_string_lossy().into_owned());
    h.action(1, "kn.choose", None);
    h.render("tree", |reply| tree_paths(reply) == ["a.md"]);
}

#[test]
fn editing_marks_the_block_working_and_save_writes_disk() {
    let (_dir, root) = vault(&[("note.md", "first\r\n")]);
    let mut h = Harness::start();
    h.connected(1, &root, 1);
    h.select_note(1, "note.md");
    let source = h.source_mode(1);
    assert_eq!(editor(&source).as_deref(), Some("first\n"));

    h.edit(1, ids::EDITOR, "first\n", "second\n");
    let dirty = h.render("dirty", |reply| reply["status"]["state"] == "working");
    assert_eq!(dirty["status"]["msg"], "1 unsaved note");

    h.key(1, "s", None, true, false);
    h.render("saved", |reply| reply["status"] == json!({}));
    let disk = std::fs::read_to_string(root.join("note.md")).unwrap();
    assert_eq!(disk, "first\r\nsecond\r\n");
}

#[test]
fn external_change_keeps_the_draft_until_reload_from_disk() {
    let (_dir, root) = vault(&[("note.md", "base\n")]);
    let mut h = Harness::start();
    h.connected(1, &root, 1);
    h.select_note(1, "note.md");
    h.source_mode(1);
    h.edit(1, ids::EDITOR, "base\n", "mine");
    h.render("dirty", |reply| reply["status"]["state"] == "working");

    std::fs::write(root.join("note.md"), "theirs\n").unwrap();
    h.changes.store(true, std::sync::atomic::Ordering::SeqCst);
    let conflicted = h.render("conflict", |reply| keyed(reply, "conflict").is_some());
    assert_eq!(editor(&conflicted).as_deref(), Some("base\nmine"));

    h.key(1, "s", None, true, false);
    h.render("save refused", |reply| keyed(reply, "error").is_some());
    assert_eq!(
        std::fs::read_to_string(root.join("note.md")).unwrap(),
        "theirs\n"
    );

    h.action(1, "kn.reload", None);
    let reloaded = h.render("reloaded", |reply| {
        keyed(reply, "conflict").is_none() && editor(reply).is_some()
    });
    assert_eq!(editor(&reloaded).as_deref(), Some("theirs\n"));
    assert_eq!(reloaded["status"], json!({}));
}

#[test]
fn task_toggle_writes_the_note_immediately() {
    let (_dir, root) = vault(&[("tasks.md", "- [ ] one\n- [ ] two\n")]);
    let mut h = Harness::start();
    h.connected(1, &root, 1);
    h.select_note(1, "tasks.md");

    h.event(1, json!({"ev": "change", "id": "main.body.note.view.x", "name": "task", "value": "1", "checked": true}));
    h.render("toggled", |reply| reply["status"] == json!({}));
    let disk = std::fs::read_to_string(root.join("tasks.md")).unwrap();
    assert_eq!(disk, "- [ ] one\n- [x] two\n");

    h.event(1, json!({"ev": "change", "name": "task", "value": 9}));
    let missing = h.wait("error toast", |reply| {
        effects(reply, "toast").any(|toast| toast["level"] == "error")
    });
    assert_eq!(missing["t"], "render");
    assert_eq!(
        std::fs::read_to_string(root.join("tasks.md")).unwrap(),
        disk
    );
}
