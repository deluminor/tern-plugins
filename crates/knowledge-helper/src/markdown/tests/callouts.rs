use super::*;

fn callouts(rendered: &Rendered) -> Vec<&Node> {
    with_class(&rendered.blocks, "kn-callout")
}

fn head(callout: &Node) -> &Node {
    &callout["c"][0]
}

fn has_body(callout: &Node) -> bool {
    !with_class(std::slice::from_ref(callout), "kn-callout-body").is_empty()
}

#[test]
fn minus_folds_by_default_and_a_toggle_opens_it() {
    let body = "> [!tip]- Tricks\n> hidden text\n";
    let vault = vault(&["a.md"]);

    let folded = vault.render("a.md", body);
    let callout = callouts(&folded)[0];
    assert!(!has_body(callout));
    assert_eq!(click(head(callout)), Some("callout=0"));
    assert_eq!(prop(head(callout), "attrs")["aria-expanded"], "false");

    let opened = vault.render_with("a.md", body, &BTreeSet::from([0]), &|_| Blob::Loading);
    let callout = callouts(&opened)[0];
    assert!(has_body(callout));
    assert!(text(callout).contains("hidden text"));
}

#[test]
fn plus_opens_by_default_and_a_toggle_folds_it() {
    let body = "> [!warning]+ Careful\n> body\n";
    let vault = vault(&["a.md"]);

    assert!(has_body(callouts(&vault.render("a.md", body))[0]));
    let toggled = vault.render_with("a.md", body, &BTreeSet::from([0]), &|_| Blob::Loading);
    assert!(!has_body(callouts(&toggled)[0]));
}

#[test]
fn a_callout_without_fold_sign_has_no_toggle_and_ignores_toggles() {
    let body = "> [!note] Plain\n> body\n";
    let rendered =
        vault(&["a.md"]).render_with("a.md", body, &BTreeSet::from([0]), &|_| Blob::Loading);

    let callout = callouts(&rendered)[0];
    assert!(has_body(callout));
    assert_eq!(click(head(callout)), None);
}

#[test]
fn untitled_callouts_use_their_capitalised_kind_and_adjacent_ones_split() {
    let body = "> [!TIP]-\n> one\n> [!faq] Why?\n> two\n";
    let rendered = vault(&["a.md"]).render("a.md", body);

    let found = callouts(&rendered);
    assert_eq!(found.len(), 2);
    assert_eq!(text(head(found[0])), "Tip");
    assert_eq!(text(head(found[1])), "Why?");
    assert_eq!(rendered.callouts, 2);
}

#[test]
fn families_pick_hue_icon_and_class() {
    let body = "> [!done] a\n\n> [!bug] b\n\n> [!cite] c\n\n> [!custom] d\n";
    let rendered = vault(&["a.md"]).render("a.md", body);

    let found = callouts(&rendered);
    let families: Vec<&str> = found
        .iter()
        .map(|c| prop(c, "attrs")["data-family"].as_str().unwrap())
        .collect();
    assert_eq!(families, ["success", "danger", "quote", "note"]);
    assert_eq!(prop(&head(found[0])["c"][0], "name"), "check");
    assert_eq!(prop(found[1], "attrs")["data-hue"], "0");
    assert!(prop(found[2], "attrs").get("data-hue").is_none());
    assert!(prop(found[3], "class")
        .as_str()
        .unwrap()
        .contains("kn-co-note"));
}

#[test]
fn fences_inside_a_callout_protect_callout_syntax() {
    let body = "> [!example]\n> ```md\n> [!note] sample\n> ```\n";
    let rendered = vault(&["a.md"]).render("a.md", body);

    assert_eq!(callouts(&rendered).len(), 1);
    let code = of_kind(&rendered.blocks, "code");
    assert_eq!(code.len(), 1);
    assert_eq!(prop(code[0], "text"), "[!note] sample");
    assert_eq!(prop(code[0], "lang"), "md");
}

#[test]
fn callout_syntax_inside_a_top_level_fence_stays_code() {
    let body = "```\n> [!note] not a callout\n```\n";
    let rendered = vault(&["a.md"]).render("a.md", body);

    assert!(callouts(&rendered).is_empty());
    assert_eq!(rendered.callouts, 0);
}
