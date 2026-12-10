mod support;

use knowledge::protocol::wire::MAX_LINE;
use serde_json::Value;
use support::*;

fn png(bytes: usize) -> Vec<u8> {
    let mut data = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    data.extend(64u32.to_be_bytes());
    data.extend(48u32.to_be_bytes());
    data.resize(bytes, 0);
    data
}

fn unavailable(reply: &Value) -> Vec<String> {
    let mut out = Vec::new();
    collect(&reply["view"], &mut out);
    out
}

fn collect(node: &Value, out: &mut Vec<String>) {
    if node["p"]["class"] == "kn-image-missing" {
        out.extend(node["p"]["text"].as_str().map(str::to_string));
    }
    match node {
        Value::Object(map) => map.values().for_each(|child| collect(child, out)),
        Value::Array(items) => items.iter().for_each(|child| collect(child, out)),
        _ => {}
    }
}

#[test]
fn images_too_large_for_one_line_show_as_unavailable() {
    let (_dir, root) = vault(&[("note.md", "![[edge.png]]\n\n![[huge.png]]\n")]);
    std::fs::write(root.join("edge.png"), png(6 * 1024 * 1024)).unwrap();
    std::fs::write(root.join("huge.png"), png(7 * 1024 * 1024)).unwrap();
    let mut h = Harness::start();
    h.connected(1, &root, 1);
    h.select_note(1, "note.md");

    let settled = h.render("both unavailable", |reply| unavailable(reply).len() == 2);
    assert_eq!(
        unavailable(&settled),
        ["Image unavailable: edge.png", "Image unavailable: huge.png"]
    );
    for reply in &h.seen {
        assert!(serde_json::to_vec(reply).unwrap().len() <= MAX_LINE);
    }
}

#[test]
fn a_note_whose_preview_exceeds_one_line_shows_a_too_large_state() {
    let body = "- item [[note]] #tag\n".repeat(24_000);
    let (_dir, root) = vault(&[("note.md", body.as_str())]);
    let mut h = Harness::start();
    h.connected(1, &root, 1);
    let opened = h.select_note(1, "note.md");

    assert!(keyed(&opened, "too-large").is_some());
    for reply in &h.seen {
        assert!(serde_json::to_vec(reply).unwrap().len() <= MAX_LINE);
    }
    h.source_mode(1);
}
