mod support;

use knowledge::protocol::wire::MAX_LINE;
use knowledge::view::ids;
use serde_json::json;
use support::*;

#[test]
fn hello_is_answered_with_ready() {
    let mut h = Harness::start();
    h.send(json!({"t": "hello", "protocol": 1}));
    let ready = h.wait("ready", |reply| reply["t"] == "ready");
    assert_eq!(ready["protocol"], 1);
    assert!(ready["version"].is_string());
}

#[test]
fn oversized_line_is_rejected_and_the_server_keeps_going() {
    let mut h = Harness::start();
    let mut line = vec![b'a'; MAX_LINE + 1];
    line.push(b'\n');
    h.raw(line);
    let log = h.wait("log", |reply| reply["t"] == "log");
    assert_eq!(log["level"], "error");
    h.hello();
}

#[test]
fn search_filters_the_tree_and_escape_clears_it() {
    let (_dir, root) = vault(&[
        ("alpha.md", "# Alpha"),
        ("beta.md", "# Beta"),
        ("dir/alphabet.md", "x"),
    ]);
    let mut h = Harness::start();
    h.connected(1, &root, 3);

    h.key(1, "/", Some("/"), false, false);
    let focused = h.wait("focus", |reply| {
        reply["frames"] == json!([["focus", ids::SEARCH]])
    });
    assert_eq!(focused["t"], "render");
    for letter in ["a", "l", "p"] {
        h.key(1, letter, Some(letter), false, false);
    }
    h.render("filtered", |reply| {
        tree_paths(reply) == ["dir", "dir/alphabet.md", "alpha.md"]
    });

    h.send(json!({"t": "event", "pane": 1, "ev": {"ev": "action", "id": ids::SEARCH, "act": "tag", "value": "#zzz"}}));
    let none = h.render("no matches", |reply| tree_paths(reply).is_empty());
    assert!(keyed(&none, "pick").is_some());

    h.key(1, "escape", None, false, false);
    h.render("cleared", |reply| {
        tree_paths(reply) == ["dir", "alpha.md", "beta.md"]
    });
}

#[test]
fn disconnect_with_a_dirty_draft_asks_first() {
    let (_dir, root) = vault(&[("note.md", "text")]);
    let mut h = Harness::start();
    h.connected(1, &root, 1);
    h.select_note(1, "note.md");
    h.source_mode(1);
    h.edit(1, ids::EDITOR, "text", "!");
    h.render("dirty", |reply| reply["status"]["state"] == "working");

    h.action(1, "kn.disconnect", None);
    let asked = h.render("confirm", |reply| {
        node(&reply["view"]["layer"], &|n| {
            n["k"] == "overlay" && n["p"]["key"] == "confirm"
        })
        .is_some()
    });
    assert_eq!(effects(&asked, "kv").count(), 0);

    h.key(1, "escape", None, false, false);
    h.render("closed", |reply| {
        node(&reply["view"]["layer"], &|n| n["k"] == "overlay").is_none()
    });

    h.action(1, "kn.disconnect", None);
    h.render("confirm again", |reply| {
        node(&reply["view"]["layer"], &|n| n["k"] == "overlay").is_some()
    });
    h.action(1, "kn.confirm", None);
    let gone = h.wait("kv cleared", |reply| effects(reply, "kv").next().is_some());
    let kv = effects(&gone, "kv").next().unwrap();
    assert_eq!(kv["key"], "root");
    assert!(kv["value"].is_null());
    assert!(keyed(&gone, "root").is_some());
    assert_eq!(gone["status"], json!({}));
    assert_eq!(
        std::fs::read_to_string(root.join("note.md")).unwrap(),
        "text"
    );
}

#[test]
fn narrow_and_wide_switches_keep_the_selection() {
    let (_dir, root) = vault(&[("a.md", "a"), ("b.md", "b")]);
    let mut h = Harness::start();
    h.connected(1, &root, 2);
    h.select_note(1, "b.md");

    h.send(json!({"t": "resize", "pane": 1, "cols": 80, "rows": 30}));
    let narrow = h.render("narrow", |reply| {
        node(&reply["view"], &|n| {
            n["k"] == "tabs" && n["p"]["key"] == "tabs"
        })
        .is_some()
    });
    let tabs = node(&narrow["view"], &|n| {
        n["k"] == "tabs" && n["p"]["key"] == "tabs"
    })
    .unwrap();
    assert_eq!(tabs["p"]["active"], "note");
    assert!(keyed(&narrow, "bar").is_some());

    h.event(1, json!({"ev": "select", "id": ids::TABS, "item": "tree"}));
    let tree = h.render("tree tab", |reply| !tree_paths(reply).is_empty());
    assert_eq!(selected(&tree).as_deref(), Some("b.md"));

    h.send(json!({"t": "resize", "pane": 1, "cols": 160, "rows": 40}));
    let wide = h.render("wide", |reply| {
        node(&reply["view"], &|n| n["k"] == "split").is_some()
    });
    assert_eq!(selected(&wide).as_deref(), Some("b.md"));
    assert!(keyed(&wide, "bar").is_some());
}

#[test]
fn saved_state_restores_view_but_never_holds_note_text() {
    let marker = "PRIVATE-BODY-7f3a";
    let (_dir, root) = vault(&[("dir/secret.md", &format!("# Title\n{marker}\n"))]);
    let mut h = Harness::start();
    h.connected(1, &root, 1);
    h.select_note(1, "dir/secret.md");
    h.source_mode(1);
    h.edit(
        1,
        ids::EDITOR,
        &format!("# Title\n{marker}\n"),
        "DRAFT-ONLY-9c1e",
    );
    let dirty = h.render("dirty", |reply| reply["status"]["state"] == "working");

    let saved = dirty["save"].clone();
    let text = saved.to_string();
    assert!(!text.contains(marker) && !text.contains("DRAFT-ONLY"));
    assert_eq!(saved["selected"], "dir/secret.md");
    assert_eq!(saved["mode"], "source");

    h.send(json!({"t": "open", "pane": 2, "cols": 160, "rows": 40, "saved": saved, "root": root}));
    let restored = h.render("restored", |reply| {
        reply["pane"] == 2 && editor(reply).is_some()
    });
    assert_eq!(selected(&restored).as_deref(), Some("dir/secret.md"));
    assert_eq!(
        editor(&restored).as_deref(),
        Some(format!("# Title\n{marker}\n").as_str())
    );
}

#[test]
fn closing_a_note_shows_the_placeholder_and_keeps_a_dirty_draft() {
    let (_dir, root) = vault(&[("a.md", "alpha"), ("b.md", "beta")]);
    let mut h = Harness::start();
    h.connected(1, &root, 2);
    let placeholder = |reply: &serde_json::Value| {
        selected(reply).is_none()
            && node(reply, &|n| n["k"] == "empty" && n["p"]["key"] == "pick").is_some()
    };

    h.select_note(1, "a.md");
    h.action(1, "kn.close", None);
    let closed = h.render("closed by button", placeholder);
    assert!(!closed.to_string().contains("kg-focus"));

    h.select_note(1, "b.md");
    h.source_mode(1);
    h.edit(1, ids::EDITOR, "beta", "!");
    h.render("dirty", |reply| reply["status"]["state"] == "working");
    h.key(1, "escape", None, false, false);
    h.key(1, "escape", None, false, false);
    let closed = h.render("closed by escape", placeholder);
    assert_eq!(closed["status"]["state"], "working");

    h.select_note(1, "b.md");
    let reopened = h.source_mode(1);
    assert_eq!(editor(&reopened).as_deref(), Some("beta!"));
}

#[test]
fn the_graph_is_a_web_page_whose_clicks_open_notes() {
    let (_dir, root) = vault(&[("a.md", "[[b]]"), ("b.md", "beta")]);
    let data = tempfile::tempdir().unwrap();
    let mut h = Harness::start_with(Some(data.path().to_path_buf()));
    h.connected(1, &root, 2);

    let web = |reply: &serde_json::Value| {
        node(reply, &|node| node["k"] == "web")
            .and_then(|node| node["p"]["url"].as_str())
            .map(str::to_string)
    };
    let shown = h.render("graph page", |reply| web(reply).is_some());
    let url = web(&shown).unwrap();
    let file = url.split("#d=").nth(1).unwrap().split('&').next().unwrap();
    assert!(data.path().join("graph").join(file).exists());
    assert!(data.path().join("graph/index.html").exists());

    h.action(1, "g.open", Some("b.md"));
    let opened = h.render("opened from the graph", |reply| {
        web(reply).is_some_and(|url| url.contains("&s=b.md&"))
    });
    assert_eq!(selected(&opened).as_deref(), Some("b.md"));
}
