use super::*;
use crate::engine::tasks::toggle_task;

const TRICKY: &str = "---\ntitle: Plan\nnote: \"- [ ] not a task\"\n---\n- [ ] one\n\n```\n- [ ] fenced\n```\n\n> - [x] quoted\n\n> [!todo]- Folded\n> - [ ] in callout\n> ```\n> - [ ] fenced in callout\n> ```\n\n1. [ ] ordered\n   - [x] nested\n\n~~~md\n- [ ] tilde fenced\n~~~\n";

fn boxes(rendered: &Rendered) -> Vec<(String, bool, String)> {
    all(&rendered.blocks)
        .into_iter()
        .filter(|node| prop(node, "tag") == "input")
        .map(|node| {
            (
                prop(node, "value").as_str().unwrap_or("").to_string(),
                prop(node, "checked").as_bool().unwrap_or(false),
                prop(node, "name").as_str().unwrap_or("").to_string(),
            )
        })
        .collect()
}

fn open_all() -> BTreeSet<usize> {
    (0..8).collect()
}

#[test]
fn ordinals_follow_toggle_task_through_frontmatter_fences_quotes_and_nesting() {
    let vault = vault(&["plan.md"]);
    let rendered = vault.render_with("plan.md", TRICKY, &open_all(), &|_| Blob::Loading);

    let found = boxes(&rendered);
    let ordinals: Vec<&str> = found.iter().map(|(value, ..)| value.as_str()).collect();
    assert_eq!(ordinals, ["0", "1", "2", "3", "4"]);
    assert!(found.iter().all(|(.., name)| name == "task"));
    assert_eq!(rendered.tasks, 5);
    assert!(!rendered.properties.is_empty());

    for (value, checked, _) in &found {
        let ordinal: usize = value.parse().unwrap();
        let flipped = toggle_task(TRICKY, ordinal).unwrap();
        let after = boxes(&vault.render_with("plan.md", &flipped, &open_all(), &|_| Blob::Loading));
        for ((other, state, _), (same, new_state, _)) in found.iter().zip(&after) {
            assert_eq!(other, same);
            if other == value {
                assert_eq!(*new_state, !checked, "ordinal {value} did not flip");
            } else {
                assert_eq!(state, new_state, "ordinal {value} flipped {other}");
            }
        }
    }
}

#[test]
fn checked_items_are_marked_done_and_lists_with_tasks_are_flagged() {
    let rendered = vault(&["a.md"]).render("a.md", "- [x] shipped\n- [ ] next\n- plain\n");

    let done = with_class(&rendered.blocks, "kn-done");
    assert_eq!(done.len(), 1);
    assert!(text(done[0]).contains("shipped"));
    assert_eq!(with_class(&rendered.blocks, "kn-tasks").len(), 1);
    assert_eq!(with_class(&rendered.blocks, "kn-task").len(), 2);
}

#[test]
fn tasks_hidden_in_a_folded_callout_still_count() {
    let body = "> [!todo]-\n> - [ ] hidden\n\n- [ ] visible\n";
    let rendered = vault(&["a.md"]).render("a.md", body);

    let found = boxes(&rendered);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].0, "1");
    assert_eq!(rendered.tasks, 2);
}
