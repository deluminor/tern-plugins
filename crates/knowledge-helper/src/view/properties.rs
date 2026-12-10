use crate::engine::NoteProperty;
use crate::tsp::{self, Node};
use serde_json::json;

fn is_tags(key: &str) -> bool {
    matches!(key.to_ascii_lowercase().as_str(), "tags" | "tag")
}

fn value(property: &NoteProperty) -> Node {
    if property.values.iter().all(String::is_empty) {
        return tsp::plain("Empty", "dim");
    }
    if !property.list {
        return tsp::plain(&property.values.join(", "), "");
    }

    let tags = is_tags(&property.key);
    let chips = property
        .values
        .iter()
        .filter(|value| !value.is_empty())
        .map(|value| {
            let label = if tags && !value.starts_with('#') {
                format!("#{value}")
            } else {
                value.clone()
            };
            let chip = tsp::node(
                "badge",
                json!({"text": label, "tone": "neutral"}),
                Vec::new(),
            );
            if tags {
                tsp::on_click(chip, &format!("tag={}", value.trim_start_matches('#')))
            } else {
                chip
            }
        })
        .collect();
    tsp::el("div", "kn-prop-chips", chips)
}

pub fn properties(list: &[NoteProperty]) -> Option<Node> {
    if list.is_empty() {
        return None;
    }
    let rows = list
        .iter()
        .enumerate()
        .map(|(index, property)| {
            let row = tsp::el(
                "div",
                "kn-prop",
                vec![
                    tsp::el(
                        "span",
                        "kn-prop-key",
                        vec![tsp::plain(&property.key, "muted")],
                    ),
                    value(property),
                ],
            );
            tsp::keyed(row, &format!("p{index}"))
        })
        .collect();
    Some(tsp::keyed(tsp::el("div", "kn-props", rows), "props"))
}
