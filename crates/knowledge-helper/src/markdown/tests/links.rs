use super::*;

fn notes() -> Vault {
    vault(&[
        "home.md",
        "projects/Target.md",
        "a/dup.md",
        "b/dup.md",
        "projects/sibling.md",
        "files/spec.pdf",
    ])
}

#[test]
fn wikilinks_resolve_with_alias_and_heading_suffix() {
    let body = "See [[Target]], [[Target|the target]] and [[Target#Section]].\n";
    let rendered = notes().render("home.md", body);

    let links = with_class(&rendered.blocks, "kn-link");
    assert_eq!(links.len(), 3);
    assert!(links
        .iter()
        .all(|link| click(link) == Some("open=projects/Target.md")));
    assert_eq!(text(links[1]), "the target");
}

#[test]
fn missing_and_ambiguous_wikilinks_are_inert_and_explain_why() {
    let rendered = notes().render("home.md", "[[Nowhere]] and [[dup]]\n");

    let missing = with_class(&rendered.blocks, "kn-missing");
    assert_eq!(missing.len(), 2);
    assert!(missing.iter().all(|node| click(node).is_none()));
    assert!(prop(missing[0], "title")
        .as_str()
        .unwrap()
        .contains("No note"));
    assert!(prop(missing[1], "title")
        .as_str()
        .unwrap()
        .contains("Several notes"));
}

#[test]
fn markdown_links_resolve_relative_to_the_note() {
    let rendered = notes().render(
        "projects/Target.md",
        "[next](sibling.md) [up](../home.md)\n",
    );

    assert_eq!(
        clicks(&rendered.blocks),
        ["open=projects/sibling.md", "open=home.md"]
    );
}

#[test]
fn external_links_autolinks_and_emails_open_externally() {
    let body = "[site](https://example.com/a?b=1) <https://tern.dev> <me@example.com>\n";
    let rendered = notes().render("home.md", body);

    assert_eq!(
        clicks(&rendered.blocks),
        [
            "ext=https://example.com/a?b=1",
            "ext=https://tern.dev",
            "ext=mailto:me@example.com"
        ]
    );
}

#[test]
fn only_web_and_mail_schemes_open_and_others_are_inert() {
    let body = "[a](HTTPS://ok.example) [b](file:///etc/hosts) [c](javascript:alert(1)) [d](vscode://x) [e](MailTo:me@x.io)\n";
    let rendered = notes().render("home.md", body);

    assert_eq!(
        clicks(&rendered.blocks),
        ["ext=HTTPS://ok.example", "ext=MailTo:me@x.io"]
    );
    let titles: Vec<&str> = with_class(&rendered.blocks, "kn-missing")
        .into_iter()
        .map(|node| prop(node, "title").as_str().unwrap())
        .collect();
    assert_eq!(
        titles,
        [
            "Link not opened: file links are blocked",
            "Link not opened: javascript links are blocked",
            "Link not opened: vscode links are blocked"
        ]
    );
}

#[test]
fn non_image_attachments_become_muted_chips() {
    let rendered = notes().render("home.md", "[spec](files/spec.pdf) ![[files/spec.pdf]]\n");

    let chips = with_class(&rendered.blocks, "kn-attachment");
    assert_eq!(chips.len(), 2);
    assert!(clicks(&rendered.blocks).is_empty());
}

#[test]
fn note_embeds_render_as_link_chips() {
    let rendered = notes().render("home.md", "![[Target]]\n");

    let embeds = with_class(&rendered.blocks, "kn-embed");
    assert_eq!(embeds.len(), 1);
    assert_eq!(click(embeds[0]), Some("open=projects/Target.md"));
    assert!(rendered.images.is_empty());
}

#[test]
fn tags_follow_obsidian_rules() {
    let body = "Read #area/dev, not C#7 or #42, (#ok-) and `#code` [#link](https://a.b)\n";
    let rendered = notes().render("home.md", body);

    let tags: Vec<String> = with_class(&rendered.blocks, "kn-tag")
        .into_iter()
        .map(|node| click(node).unwrap().to_string())
        .collect();
    assert_eq!(tags, ["tag=area/dev", "tag=ok"]);
}

#[test]
fn highlights_wrap_marks_and_keep_tags_inside() {
    let rendered = notes().render("home.md", "a ==bright #idea== b == c\n");

    let marks = with_class(&rendered.blocks, "kn-mark");
    assert_eq!(marks.len(), 1);
    assert_eq!(text(marks[0]), "bright #idea");
    assert_eq!(clicks(std::slice::from_ref(marks[0])), ["tag=idea"]);
    assert!(text(&rendered.blocks[0]).ends_with(" b == c"));
}
