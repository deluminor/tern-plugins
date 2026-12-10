mod support;

use serde_json::{json, Value};
use support::*;

fn call(h: &mut Harness, id: &str, method: &str, params: Value) -> Value {
    h.send(json!({"t": "agent", "id": id, "method": method, "params": params}));
    h.wait(id, |reply| reply["t"] == "agent" && reply["id"] == id)
}

#[test]
fn repeated_request_ids_return_the_first_result_without_writing_again() {
    let (_dir, root) = vault(&[("note.md", "- [ ] one\n")]);
    let mut h = Harness::start();
    h.connected(1, &root, 1);
    let read = call(&mut h, "r", "knowledge.read", json!({"path": "note.md"}));
    let revision = read["result"]["revision"].clone();

    let write =
        json!({"path": "note.md", "body": "- [ ] two\n", "expected": revision, "requestId": "w1"});
    let first = call(&mut h, "a", "knowledge.write", write.clone());
    assert!(first.get("result").is_some(), "{first}");
    std::fs::write(root.join("note.md"), "- [ ] theirs\n").unwrap();
    let again = call(&mut h, "b", "knowledge.write", write);
    assert_eq!(again["result"], first["result"]);
    assert_eq!(
        std::fs::read_to_string(root.join("note.md")).unwrap(),
        "- [ ] theirs\n"
    );

    let current = call(&mut h, "r2", "knowledge.read", json!({"path": "note.md"}));
    let toggle = json!({"path": "note.md", "ordinal": 0, "expected": current["result"]["revision"], "requestId": "t1"});
    let toggled = call(&mut h, "c", "knowledge.toggle_task", toggle.clone());
    assert_eq!(toggled["result"]["checked"], true);
    let repeated = call(&mut h, "d", "knowledge.toggle_task", toggle);
    assert_eq!(repeated["result"], toggled["result"]);
    assert_eq!(
        std::fs::read_to_string(root.join("note.md")).unwrap(),
        "- [x] theirs\n"
    );
}
