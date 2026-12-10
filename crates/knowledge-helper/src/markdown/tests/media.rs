use super::*;

fn assets() -> Vault {
    vault(&[
        "notes/day.md",
        "notes/img/cat.png",
        "attachments/deep/dog.jpg",
    ])
}

fn loaded(path: &str) -> Blob {
    match path {
        "notes/img/cat.png" => Blob::Ready(BlobRef {
            id: "abc".into(),
            width: 800,
            height: 600,
        }),
        "attachments/deep/dog.jpg" => Blob::Failed,
        _ => Blob::Loading,
    }
}

#[test]
fn resolved_and_loaded_images_draw_their_blob_scaled_to_the_width() {
    let rendered = assets().render_with(
        "notes/day.md",
        "![[cat.png|300]]\n",
        &BTreeSet::new(),
        &loaded,
    );

    let image = &rendered.blocks[0];
    assert_eq!(image["k"], "image");
    assert_eq!(prop(image, "blob"), "abc");
    assert_eq!(prop(image, "w"), 300);
    assert_eq!(prop(image, "h"), 225);
    assert_eq!(prop(image, "alt"), "cat.png");
    assert_eq!(click(image), Some("asset=notes/img/cat.png"));
    assert_eq!(
        rendered.images,
        [ImageUse {
            path: "notes/img/cat.png".into(),
            width: Some(300),
            alt: "cat.png".into()
        }]
    );
}

#[test]
fn images_still_loading_render_without_a_blob() {
    let rendered = assets().render("notes/day.md", "![a dog|120](dog.jpg)\n");

    let image = &rendered.blocks[0];
    assert_eq!(image["k"], "image");
    assert!(prop(image, "blob").is_null());
    assert_eq!(prop(image, "alt"), "a dog");
    assert_eq!(prop(image, "w"), 120);
    assert_eq!(rendered.images[0].path, "attachments/deep/dog.jpg");
}

#[test]
fn unresolved_images_say_so_with_their_alt() {
    let rendered = assets().render("notes/day.md", "![[ghost.png]] and ![Lost](lost.png)\n");

    let missing: Vec<String> = with_class(&rendered.blocks, "kn-image-missing")
        .into_iter()
        .map(text)
        .collect();
    assert_eq!(
        missing,
        ["Image unavailable: ghost.png", "Image unavailable: Lost"]
    );
    assert!(rendered.images.is_empty());
}

#[test]
fn remote_images_are_inert_chips_tern_never_fetches() {
    let rendered = assets().render(
        "notes/day.md",
        "Hi ![pixel](https://track.example/p.gif?u=1) there\n",
    );

    assert!(of_kind(&rendered.blocks, "image").is_empty());
    let leaked = of_kind(&rendered.blocks, "md")
        .into_iter()
        .any(|node| text(node).contains("track.example"));
    assert!(!leaked);
    let chip = with_class(&rendered.blocks, "kn-chip")[0];
    assert_eq!(text(chip), "pixel");
    assert_eq!(click(chip), Some("ext=https://track.example/p.gif?u=1"));
}

#[test]
fn file_images_are_blocked_chips_without_an_open_action() {
    let rendered = assets().render("notes/day.md", "![secret](file:///etc/passwd.png)\n");

    assert!(of_kind(&rendered.blocks, "image").is_empty());
    let chip = with_class(&rendered.blocks, "kn-chip")[0];
    assert_eq!(click(chip), None);
    assert_eq!(
        prop(chip, "title"),
        "Link not opened: file links are blocked"
    );
}

#[test]
fn images_that_failed_to_load_say_unavailable() {
    let rendered = assets().render_with(
        "notes/day.md",
        "![a dog](dog.jpg)\n",
        &BTreeSet::new(),
        &loaded,
    );

    assert!(of_kind(&rendered.blocks, "image").is_empty());
    let missing = with_class(&rendered.blocks, "kn-image-missing");
    assert_eq!(text(missing[0]), "Image unavailable: a dog");
}

#[test]
fn links_to_image_attachments_show_the_image() {
    let rendered = assets().render("notes/day.md", "[cat](img/cat.png)\n");

    assert_eq!(of_kind(&rendered.blocks, "image").len(), 1);
    assert_eq!(rendered.images[0].path, "notes/img/cat.png");
}
