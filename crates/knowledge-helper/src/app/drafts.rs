use super::field::Field;
use crate::engine::documents::{from_editor, to_editor};
use crate::engine::VaultDocument;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draft {
    pub revision: String,
    pub disk: String,
    pub crlf: bool,
    pub field: Field,
    pub conflict: bool,
}

impl Draft {
    pub fn from_document(document: &VaultDocument) -> Self {
        let (text, crlf) = to_editor(&document.body);
        Self {
            revision: document.revision.clone(),
            field: Field::new(&text),
            disk: text,
            crlf,
            conflict: false,
        }
    }

    pub fn text(&self) -> &str {
        &self.field.text
    }

    pub fn edited(&self) -> bool {
        self.field.text != self.disk
    }

    pub fn dirty(&self) -> bool {
        self.conflict || self.edited()
    }

    pub fn body(&self) -> String {
        from_editor(&self.field.text, self.crlf)
    }

    pub fn reconcile(&mut self, document: &VaultDocument) {
        if document.revision == self.revision {
            return;
        }

        let (text, crlf) = to_editor(&document.body);
        if self.edited() && self.field.text != text {
            self.conflict = true;
            self.disk = text;
            self.crlf = crlf;
            return;
        }
        if self.conflict {
            return;
        }

        let edited = self.edited();
        self.revision = document.revision.clone();
        self.crlf = crlf;
        if !edited {
            self.field.replace_all(&text);
        }
        self.disk = text;
    }

    pub fn saved(&mut self, document: &VaultDocument) {
        let (text, crlf) = to_editor(&document.body);
        self.revision = document.revision.clone();
        self.disk = text;
        self.crlf = crlf;
        self.conflict = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::documents::revision;

    fn document(body: &str) -> VaultDocument {
        VaultDocument {
            path: "a.md".into(),
            body: body.into(),
            revision: revision(body.as_bytes()),
        }
    }

    #[test]
    fn crlf_notes_round_trip_through_the_editor() {
        let draft = Draft::from_document(&document("Line\r\nTwo\r\n"));
        assert_eq!(draft.text(), "Line\nTwo\n");
        assert_eq!(draft.body(), "Line\r\nTwo\r\n");
    }

    #[test]
    fn clean_draft_follows_disk_changes() {
        let mut draft = Draft::from_document(&document("one"));
        draft.reconcile(&document("two"));
        assert_eq!(draft.text(), "two");
        assert!(!draft.dirty());
    }

    #[test]
    fn edited_draft_keeps_text_and_flags_conflict_on_disk_change() {
        let mut draft = Draft::from_document(&document("one"));
        draft.field.replace_all("mine");
        draft.reconcile(&document("theirs"));
        assert!(draft.conflict);
        assert_eq!(draft.text(), "mine");
        assert_eq!(draft.revision, revision(b"one"));
    }

    #[test]
    fn edit_matching_disk_change_is_not_a_conflict() {
        let mut draft = Draft::from_document(&document("one"));
        draft.field.replace_all("same");
        draft.reconcile(&document("same"));
        assert!(!draft.dirty());
        assert_eq!(draft.revision, revision(b"same"));
    }
}
