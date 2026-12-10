use super::*;

fn note(path: &str) -> VaultNote {
    VaultNote {
        path: path.into(),
        title: path.into(),
        aliases: Vec::new(),
        tags: Vec::new(),
        links: Vec::new(),
    }
}

fn names(rows: &[Row]) -> Vec<&str> {
    rows.iter().map(|row| row.path.as_str()).collect()
}

#[test]
fn folders_come_first_case_insensitively_and_start_folded() {
    let notes = [
        note("b.md"),
        note("Zeta/x.md"),
        note("alpha/y.md"),
        note("A.md"),
    ];
    let visible: Vec<&VaultNote> = notes.iter().collect();
    let rows = rows(&visible, &BTreeSet::new(), false);
    assert_eq!(names(&rows), ["alpha", "Zeta", "A.md", "b.md"]);
}

#[test]
fn search_opens_every_folder_with_a_match() {
    let notes = [note("deep/inner/hit.md"), note("other/miss.md")];
    let visible = visible(&notes, "HIT");
    let rows = rows(&visible, &BTreeSet::new(), true);
    assert_eq!(names(&rows), ["deep", "deep/inner", "deep/inner/hit.md"]);
}

#[test]
fn keyboard_walks_into_and_out_of_folders() {
    let notes = [note("dir/a.md"), note("top.md")];
    let visible: Vec<&VaultNote> = notes.iter().collect();
    let mut state = TreeState::default();

    let rows_now = |state: &TreeState| rows(&visible, &state.expanded, false);
    state.key("down", &rows_now(&state));
    assert_eq!(state.cursor.as_deref(), Some("dir"));
    state.key("right", &rows_now(&state));
    state.key("right", &rows_now(&state));
    assert_eq!(state.cursor.as_deref(), Some("dir/a.md"));
    assert!(
        matches!(state.key("enter", &rows_now(&state)), Some(Move::Open(path)) if path == "dir/a.md")
    );
    state.key("left", &rows_now(&state));
    assert_eq!(state.cursor.as_deref(), Some("dir"));
    state.key("left", &rows_now(&state));
    assert!(state.expanded.is_empty());
}

#[test]
fn reveal_expands_every_ancestor() {
    let mut state = TreeState::default();
    state.reveal("a/b/c.md");
    assert_eq!(state.expanded.iter().collect::<Vec<_>>(), ["a", "a/b"]);
}
