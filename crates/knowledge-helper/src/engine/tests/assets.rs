use super::super::*;

fn entry(path: &str) -> VaultEntry {
    VaultEntry {
        path: path.into(),
        name: path.rsplit('/').next().unwrap().into(),
        is_dir: false,
        is_markdown: path.ends_with(".md"),
    }
}

fn entries() -> Vec<VaultEntry> {
    vec![
        entry("Daily/today.md"),
        entry("Daily/photo.png"),
        entry("attachments/banner.webp"),
        entry("deep/nested/banner.webp"),
        entry("notes.txt"),
    ]
}

#[test]
fn images_resolve_beside_the_note_from_the_root_or_by_name() {
    let entries = entries();
    assert_eq!(
        find_asset(&entries, "Daily/today.md", "photo.png").as_deref(),
        Some("Daily/photo.png")
    );
    assert_eq!(
        find_asset(&entries, "Daily/today.md", "attachments/banner.webp").as_deref(),
        Some("attachments/banner.webp")
    );
    assert_eq!(
        find_asset(&entries, "x.md", "banner.webp").as_deref(),
        Some("attachments/banner.webp")
    );
    assert_eq!(find_asset(&entries, "x.md", "Banner%20Missing.png"), None);
    assert_eq!(
        find_asset(&entries, "x.md", "notes.txt"),
        None,
        "only images embed"
    );
}

#[test]
fn images_are_read_with_a_mime_and_size_caps() {
    let fixture = super::Fixture::new();
    fixture.write_bytes("pics/a.PNG", b"\x89PNG");
    fixture.write("pics/icon.svg", "<svg/>");
    fixture.write("note.md", "Note");
    let (bytes, mime) = read_image(&fixture.0, "pics/a.PNG").unwrap();
    assert_eq!((bytes.as_slice(), mime), (&b"\x89PNG"[..], "image/png"));
    assert_eq!(
        read_image(&fixture.0, "pics/icon.svg").unwrap().1,
        "image/svg+xml"
    );

    fixture.write(
        "big.svg",
        &"x".repeat(constants::MAX_SVG_BYTES as usize + 1),
    );
    assert!(read_image(&fixture.0, "big.svg")
        .unwrap_err()
        .contains("256 KiB"));
    for path in [
        "note.md",
        "missing.png",
        "../a.png",
        ".hidden/a.png",
        "pics",
    ] {
        assert!(read_image(&fixture.0, path).is_err(), "{path}");
    }
}

#[cfg(unix)]
#[test]
fn linked_images_are_refused() {
    let fixture = super::Fixture::new();
    let outside = super::Fixture::new();
    outside.write("secret.png", "png");
    std::os::unix::fs::symlink(outside.0.join("secret.png"), fixture.0.join("a.png")).unwrap();
    assert!(read_image(&fixture.0, "a.png").is_err());
}
