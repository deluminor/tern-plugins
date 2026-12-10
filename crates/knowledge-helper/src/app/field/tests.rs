use super::*;
use crate::protocol::wire::KeyInput;

fn key(name: &str) -> KeyInput {
    KeyInput {
        name: name.into(),
        ..KeyInput::default()
    }
}

fn typed(text: &str) -> KeyInput {
    KeyInput {
        name: text.into(),
        text: Some(text.into()),
        ..KeyInput::default()
    }
}

fn edit(from: usize, to: usize, text: &str, cursor: usize, len: usize) -> Edit<'_> {
    Edit {
        from,
        to,
        text,
        cursor,
        len,
    }
}

#[test]
fn edits_use_utf16_offsets_around_astral_characters() {
    let mut field = Field::new("a😀b");
    assert_eq!(field.apply_edit(&edit(3, 4, "c", 4, 4)), Outcome::Changed);
    assert_eq!(field.text, "a😀c");
    assert_eq!(field.apply_edit(&edit(1, 3, "", 1, 4)), Outcome::Changed);
    assert_eq!(field.text, "ac");
}

#[test]
fn stale_edit_with_wrong_length_is_ignored() {
    let mut field = Field::new("abc");
    assert_eq!(field.apply_edit(&edit(0, 1, "x", 1, 5)), Outcome::Ignored);
    assert_eq!(field.text, "abc");
}

#[test]
fn backspace_removes_a_whole_astral_character() {
    let mut field = Field::new("x😀");
    field.key(&key("backspace"), true);
    assert_eq!(field.text, "x");
    assert_eq!(field.cursor, 1);
}

#[test]
fn typing_replaces_a_select_all_selection() {
    let mut field = Field::new("old text");
    field.key(
        &KeyInput {
            name: "a".into(),
            meta: true,
            ..KeyInput::default()
        },
        true,
    );
    field.key(&typed("n"), true);
    assert_eq!(field.text, "n");
}

#[test]
fn undo_and_redo_restore_text() {
    let mut field = Field::new("");
    field.key(&typed("a"), true);
    field.key(&key("enter"), true);
    field.key(&typed("b"), true);
    assert_eq!(field.text, "a\nb");
    field.undo();
    field.undo();
    assert_eq!(field.text, "a");
    field.redo();
    assert_eq!(field.text, "a\n");
}

#[test]
fn single_line_field_ignores_enter_and_flattens_pasted_newlines() {
    let mut field = Field::new("");
    assert_eq!(field.key(&key("enter"), false), Outcome::Ignored);
    field.key(
        &KeyInput {
            name: "paste".into(),
            text: Some("a\nb".into()),
            ..KeyInput::default()
        },
        false,
    );
    assert_eq!(field.text, "a b");
}

#[test]
fn vertical_moves_keep_the_column_and_stop_at_edges() {
    let mut field = Field::new("abcd\nxy\nlonger");
    field.cursor = 3;
    field.key(&key("down"), true);
    assert_eq!(field.cursor, 7);
    field.key(&key("down"), true);
    assert_eq!(field.cursor, 10);
    assert_eq!(field.key(&key("down"), true), Outcome::Ignored);
    field.key(&key("up"), true);
    field.key(&key("up"), true);
    assert_eq!(field.cursor, 2);
    assert_eq!(field.key(&key("up"), true), Outcome::Ignored);
}
