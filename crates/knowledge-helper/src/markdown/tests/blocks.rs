use super::*;

fn doc(body: &str) -> Rendered {
    vault(&["a.md"]).render("a.md", body)
}

#[test]
fn frontmatter_becomes_properties_and_is_not_rendered() {
    let rendered = doc("---\nstatus: draft\n---\n# Title\n");

    assert_eq!(rendered.properties[0].key, "status");
    assert_eq!(rendered.blocks.len(), 1);
    assert_eq!(text(&rendered.blocks[0]), "Title");
}

#[test]
fn headings_map_deep_levels_onto_h4() {
    let rendered = doc("# One\n\n##### Five\n");

    assert_eq!(prop(&rendered.blocks[0], "tag"), "h1");
    assert_eq!(prop(&rendered.blocks[1], "tag"), "h4");
    assert!(prop(&rendered.blocks[1], "class")
        .as_str()
        .unwrap()
        .contains("kn-h5"));
}

#[test]
fn blocks_are_keyed_by_position_and_stable_across_renders() {
    let body = "# A\n\npara\n\n> [!note]\n> x\n\n- item\n";
    let first = doc(body);
    let keys: Vec<&str> = first
        .blocks
        .iter()
        .map(|block| prop(block, "key").as_str().unwrap())
        .collect();

    assert_eq!(keys, ["b0", "b1", "b2", "b3"]);
    assert_eq!(first.blocks, doc(body).blocks);
}

#[test]
fn code_blocks_keep_their_language_and_text() {
    let rendered = doc("```rust title=x\nfn main() {}\n```\n\n    indented\n");

    let code = of_kind(&rendered.blocks, "code");
    assert_eq!(prop(code[0], "lang"), "rust");
    assert_eq!(prop(code[0], "text"), "fn main() {}");
    assert!(prop(code[1], "lang").is_null());
    assert_eq!(prop(code[1], "text"), "indented");
}

#[test]
fn mermaid_falls_back_to_tern_markdown_and_math_to_math_nodes() {
    let body = "```mermaid\ngraph TD\nA-->B\n```\n\n```math\nx^2\n```\n\nEuler: $e^{i\\pi}+1=0$ done\n\n$$\n\\int f\n$$\n";
    let rendered = doc(body);

    let md: Vec<&str> = of_kind(&rendered.blocks, "md")
        .into_iter()
        .map(|node| prop(node, "text").as_str().unwrap())
        .collect();
    assert_eq!(md, ["```mermaid\ngraph TD\nA-->B\n```"]);
    let math: Vec<(&str, bool)> = of_kind(&rendered.blocks, "math")
        .into_iter()
        .map(|node| {
            let display = prop(node, "display").as_bool().unwrap_or(false);
            (prop(node, "text").as_str().unwrap(), display)
        })
        .collect();
    assert_eq!(
        math,
        [("x^2", true), ("e^{i\\pi}+1=0", false), ("\\int f", true)]
    );
    assert_eq!(prop(&rendered.blocks[2], "tag"), "p");
}

#[test]
fn math_paragraphs_render_their_links_through_the_preview() {
    let rendered = doc("See $x^2$ and [site](https://example.com) ![t](https://t.example/p.gif)\n");

    assert!(of_kind(&rendered.blocks, "md").is_empty());
    assert_eq!(prop(of_kind(&rendered.blocks, "math")[0], "text"), "x^2");
    assert_eq!(
        clicks(&rendered.blocks),
        ["ext=https://example.com", "ext=https://t.example/p.gif"]
    );
}

#[test]
fn tables_split_head_and_body_with_alignment() {
    let rendered = doc("| Name | Size |\n| :--- | ---: |\n| [[a]] | 2 |\n");

    let table = &rendered.blocks[0];
    assert_eq!(prop(table, "tag"), "table");
    let head = &table["c"][0];
    assert_eq!(prop(head, "tag"), "thead");
    assert_eq!(prop(&head["c"][0]["c"][1], "attrs")["data-align"], "right");
    let body = &table["c"][1];
    assert_eq!(prop(body, "tag"), "tbody");
    assert_eq!(prop(&body["c"][0]["c"][0], "tag"), "td");
    assert_eq!(clicks(std::slice::from_ref(body)), ["open=a.md"]);
}

#[test]
fn inline_styles_quotes_rules_and_footnotes_render() {
    let body = "*em* **strong** ~~gone~~ `code`[^n]\n\n> quoted\n\n---\n\n[^n]: The note.\n";
    let rendered = doc(body);

    for class in [
        "kn-em",
        "kn-strong",
        "kn-del",
        "kn-code",
        "kn-fnref",
        "kn-quote",
        "kn-hr",
    ] {
        assert_eq!(with_class(&rendered.blocks, class).len(), 1, "{class}");
    }
    let footnote = with_class(&rendered.blocks, "kn-footnote");
    assert!(text(footnote[0]).contains("The note."));
}

#[test]
fn soft_line_breaks_are_kept_like_obsidian() {
    let rendered = doc("one\ntwo\n");

    assert_eq!(with_class(&rendered.blocks, "kn-br").len(), 1);
}

#[test]
fn ordered_lists_keep_their_start_and_nest() {
    let rendered = doc("3. three\n   - inner\n4. four\n");

    let list = &rendered.blocks[0];
    assert_eq!(prop(list, "tag"), "ol");
    assert_eq!(prop(list, "attrs")["data-start"], "3");
    let nested = all(std::slice::from_ref(list))
        .into_iter()
        .filter(|node| prop(node, "tag") == "ul")
        .count();
    assert_eq!(nested, 1);
}
