use serde_json::Value;
use std::collections::HashMap;

#[derive(Default)]
pub struct Views(HashMap<u64, Value>);

impl Views {
    pub fn absorb(&mut self, reply: &mut Value) {
        if reply["t"] != "render" {
            return;
        }
        let Some(pane) = reply["pane"].as_u64() else {
            return;
        };

        if let Some(view) = reply.get("view") {
            self.0.insert(pane, view.clone());
            return;
        }
        let Some(ops) = reply.get("patch").and_then(Value::as_array).cloned() else {
            return;
        };
        let view = self
            .0
            .get_mut(&pane)
            .expect("a patch arrives only after a full view");
        for op in &ops {
            apply(view, op);
        }
        reply["view"] = view.clone();
    }
}

fn apply(view: &mut Value, op: &Value) {
    let at = op["at"].as_array().expect("patch op has a path");
    let region = at[0].as_str().expect("patch path starts with a region");
    let mut target = &mut view[region];
    for index in &at[1..] {
        target = &mut target["c"][index.as_u64().expect("child index") as usize];
    }

    if let Some(node) = op.get("node") {
        *target = node.clone();
        return;
    }
    if let Some(set) = op.get("set").and_then(Value::as_object) {
        for (key, value) in set.iter().filter(|(_, value)| !value.is_null()) {
            target["p"][key] = value.clone();
        }
    }
    if let (Some(unset), Some(props)) = (
        op.get("unset").and_then(Value::as_array),
        target["p"].as_object_mut(),
    ) {
        for key in unset {
            props.remove(key.as_str().unwrap_or_default());
        }
    }
}
