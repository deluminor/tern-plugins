use serde_json::{json, Map, Value};

pub type Node = Value;

pub fn node(kind: &str, props: Value, children: Vec<Node>) -> Node {
    let mut out = Map::new();
    out.insert("k".into(), Value::String(kind.into()));
    if let Value::Object(map) = &props {
        if !map.is_empty() {
            out.insert("p".into(), props);
        }
    }
    if !children.is_empty() {
        out.insert("c".into(), Value::Array(children));
    }
    Value::Object(out)
}

pub fn span(text: &str, style: &str) -> Value {
    if style.is_empty() {
        json!({ "t": text })
    } else {
        json!({ "t": text, "s": style })
    }
}

pub fn text(spans: Vec<Value>) -> Node {
    node("text", json!({ "spans": spans }), Vec::new())
}

pub fn plain(content: &str, style: &str) -> Node {
    text(vec![span(content, style)])
}

pub fn col(gap: &str, children: Vec<Node>) -> Node {
    node("col", json!({ "gap": gap }), children)
}

pub fn row(gap: &str, children: Vec<Node>) -> Node {
    node("row", json!({ "gap": gap }), children)
}

pub fn el(tag: &str, class: &str, children: Vec<Node>) -> Node {
    let props = if class.is_empty() {
        json!({ "tag": tag })
    } else {
        json!({ "tag": tag, "class": class })
    };
    node("el", props, children)
}

pub fn set(mut target: Node, key: &str, value: Value) -> Node {
    if let Value::Object(map) = &mut target {
        let props = map.entry("p").or_insert_with(|| Value::Object(Map::new()));
        if let Value::Object(props) = props {
            props.insert(key.into(), value);
        }
    }
    target
}

pub fn keyed(target: Node, key: &str) -> Node {
    set(target, "key", Value::String(key.into()))
}

pub fn on_click(target: Node, action: &str) -> Node {
    set(target, "actions", json!({ "click": action }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_props_and_children_are_left_out() {
        assert_eq!(node("col", json!({}), Vec::new()), json!({ "k": "col" }));
    }

    #[test]
    fn set_creates_props_when_missing() {
        let target = set(node("rule", json!({}), Vec::new()), "key", json!("a"));
        assert_eq!(target, json!({ "k": "rule", "p": { "key": "a" } }));
    }
}
