use serde_json::{json, Map, Value};

const REGIONS: [&str; 3] = ["main", "dock", "layer"];

pub fn diff(old: &Value, new: &Value) -> Vec<Value> {
    let mut ops = Vec::new();
    for region in REGIONS {
        match (old.get(region), new.get(region)) {
            (Some(before), Some(after)) => {
                let mut at = vec![json!(region)];
                node(before, after, &mut at, &mut ops);
            }
            (None, None) => {}
            (_, after) => ops.push(json!({
                "at": [region],
                "node": after.cloned().unwrap_or_else(|| json!({ "k": "col" })),
            })),
        }
    }
    ops
}

fn children(node: &Value) -> &[Value] {
    node.get("c")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

fn node(before: &Value, after: &Value, at: &mut Vec<Value>, ops: &mut Vec<Value>) {
    let old_children = children(before);
    let new_children = children(after);
    let rekeyed = before.pointer("/p/key") != after.pointer("/p/key");
    if rekeyed || before.get("k") != after.get("k") || old_children.len() != new_children.len() {
        ops.push(json!({ "at": at.clone(), "node": after }));
        return;
    }

    if before.get("p") != after.get("p") {
        ops.push(props(before.get("p"), after.get("p"), at));
    }
    for (index, (old_child, new_child)) in old_children.iter().zip(new_children).enumerate() {
        at.push(json!(index));
        node(old_child, new_child, at, ops);
        at.pop();
    }
}

fn props(before: Option<&Value>, after: Option<&Value>, at: &[Value]) -> Value {
    let empty = Map::new();
    let old = before.and_then(Value::as_object).unwrap_or(&empty);
    let new = after.and_then(Value::as_object).unwrap_or(&empty);
    let set: Map<String, Value> = new
        .iter()
        .filter(|(key, value)| !value.is_null() && old.get(*key) != Some(*value))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    let unset: Vec<&String> = old
        .iter()
        .filter(|(key, value)| !value.is_null() && new.get(*key).is_none_or(Value::is_null))
        .map(|(key, _)| key)
        .collect();

    let mut op = json!({ "at": at });
    if !set.is_empty() {
        op["set"] = Value::Object(set);
    }
    if !unset.is_empty() {
        op["unset"] = json!(unset);
    }
    op
}

pub fn size(value: &Value) -> usize {
    serde_json::to_vec(value)
        .map(|bytes| bytes.len())
        .unwrap_or(usize::MAX)
}

pub fn worth_it(ops: &[Value], full_size: usize) -> bool {
    let patch = serde_json::to_vec(ops)
        .map(|bytes| bytes.len())
        .unwrap_or(usize::MAX);
    patch.saturating_mul(2) < full_size
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stage(class: &str, labels: &[&str]) -> Value {
        let kids: Vec<Value> = labels
            .iter()
            .map(|label| json!({ "k": "el", "p": { "text": label } }))
            .collect();
        json!({ "main": { "k": "col", "c": [{ "k": "el", "p": { "class": class }, "c": kids }] } })
    }

    #[test]
    fn a_prop_change_patches_only_that_node() {
        let ops = diff(
            &stage("kg-yaw-1", &["a", "b"]),
            &stage("kg-yaw-2", &["a", "b"]),
        );
        assert_eq!(
            ops,
            vec![json!({ "at": ["main", 0], "set": { "class": "kg-yaw-2" } })]
        );
    }

    #[test]
    fn a_changed_child_count_replaces_the_parent() {
        let ops = diff(&stage("s", &["a"]), &stage("s", &["a", "b"]));
        assert_eq!(ops.len(), 1);
        assert_eq!(ops[0]["at"], json!(["main", 0]));
        assert_eq!(ops[0]["node"]["c"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn removed_props_are_unset_by_name() {
        let before = json!({ "main": { "k": "col", "p": { "gap": "sm", "key": "a" } } });
        let after = json!({ "main": { "k": "col", "p": { "key": "a" } } });
        assert_eq!(
            diff(&before, &after),
            vec![json!({ "at": ["main"], "unset": ["gap"] })]
        );
    }

    #[test]
    fn props_that_become_null_are_unset_not_set() {
        let before = json!({ "main": { "k": "el", "p": { "anchor": 3, "text": "a" } } });
        let after = json!({ "main": { "k": "el", "p": { "anchor": null, "text": "b" } } });
        assert_eq!(
            diff(&before, &after),
            vec![json!({ "at": ["main"], "set": { "text": "b" }, "unset": ["anchor"] })]
        );
    }

    #[test]
    fn region_appearing_or_vanishing_is_replaced() {
        let before =
            json!({ "main": { "k": "col" }, "layer": { "k": "col", "c": [{ "k": "el" }] } });
        let after = json!({ "main": { "k": "col" } });
        assert_eq!(
            diff(&before, &after),
            vec![json!({ "at": ["layer"], "node": { "k": "col" } })]
        );
    }

    #[test]
    fn a_full_rewrite_is_not_worth_patching() {
        let before = stage("a", &["x"]);
        let after = json!({ "main": { "k": "row", "c": [{ "k": "el", "p": { "text": "y" } }] } });
        assert!(!worth_it(&diff(&before, &after), size(&after)));
        let small = diff(&stage("a", &["x"; 50]), &stage("b", &["x"; 50]));
        assert!(worth_it(&small, size(&stage("b", &["x"; 50]))));
    }

    #[test]
    fn a_child_with_a_new_key_is_replaced_not_restyled() {
        let keyed = |key: &str| json!({ "main": { "k": "col", "c": [{ "k": "el", "p": { "key": key, "class": key } }] } });
        let ops = diff(&keyed("l:a"), &keyed("l:b"));
        assert_eq!(
            ops,
            vec![
                json!({ "at": ["main", 0], "node": { "k": "el", "p": { "key": "l:b", "class": "l:b" } } })
            ]
        );
    }
}
