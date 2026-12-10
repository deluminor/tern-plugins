use knowledge::view::ids;
use serde_json::Value;

pub fn node<'a>(value: &'a Value, matches: &dyn Fn(&Value) -> bool) -> Option<&'a Value> {
    if value.get("k").is_some() && matches(value) {
        return Some(value);
    }
    match value {
        Value::Object(map) => map.values().find_map(|child| node(child, matches)),
        Value::Array(list) => list.iter().find_map(|child| node(child, matches)),
        _ => None,
    }
}

pub fn keyed<'a>(reply: &'a Value, key: &str) -> Option<&'a Value> {
    node(&reply["view"], &|n| n["p"]["key"] == key)
}

pub fn tree_paths(reply: &Value) -> Vec<String> {
    let Some(list) = node(&reply["view"], &|n| {
        n["k"] == "list" && n["p"]["key"] == "list"
    }) else {
        return Vec::new();
    };
    list["c"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| ids::decode_key(item["p"]["key"].as_str()?))
                .collect()
        })
        .unwrap_or_default()
}

pub fn selected(reply: &Value) -> Option<String> {
    let list = node(&reply["view"], &|n| {
        n["k"] == "list" && n["p"]["key"] == "list"
    })?;
    let id = list["p"]["selected"].as_str()?;
    ids::decode_key(id.rsplit('.').next()?)
}

pub fn editor(reply: &Value) -> Option<String> {
    node(&reply["view"], &|n| n["k"] == "editor")
        .and_then(|editor| editor["p"]["text"].as_str().map(String::from))
}

pub fn effects<'a>(reply: &'a Value, kind: &'a str) -> impl Iterator<Item = &'a Value> {
    reply["effects"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(move |effect| effect["t"] == kind)
}
