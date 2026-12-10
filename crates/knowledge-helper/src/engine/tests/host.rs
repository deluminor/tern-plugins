use super::super::*;
use super::Fixture;

#[test]
fn load_root_gives_a_fresh_connection_for_a_saved_root() {
    let vault = Fixture::new();
    let host = VaultHost::new();
    let root = vault.0.to_string_lossy().into_owned();
    let ConnectionState::Ready(first) = host.load_root(Some(&root)).unwrap() else {
        panic!("expected a ready vault");
    };
    let ConnectionState::Ready(second) = host.load_root(Some(&root)).unwrap() else {
        panic!("expected a ready vault");
    };
    assert_eq!(first.root, root);
    assert_ne!(first.id, second.id);
    assert_eq!(host.load_root(None).unwrap(), ConnectionState::Empty);
}

#[test]
fn an_invalid_saved_root_is_broken_and_blocks_reads() {
    let data = Fixture::new();
    let file = data.0.join("not-a-directory");
    std::fs::write(&file, "x").unwrap();
    let host = VaultHost::new();
    let ConnectionState::Broken(reason) = host.load_root(Some(&file.to_string_lossy())).unwrap()
    else {
        panic!("expected a broken connection");
    };
    assert_eq!(reason, "Vault path must be a directory.");
    assert_eq!(host.read("a.md").unwrap_err(), reason);
    assert_eq!(host.scan().unwrap_err(), NO_VAULT);
}

#[test]
fn switching_vaults_drops_the_previous_vaults_notes() {
    let first = Fixture::new();
    let second = Fixture::new();
    first.write("first.md", "First");
    second.write("second.md", "Second");
    let host = VaultHost::new();
    host.connect_root(&first.0.to_string_lossy()).unwrap();
    assert_eq!(host.scan().unwrap().notes[0].path, "first.md");
    let connection = host.connect_root(&second.0.to_string_lossy()).unwrap();
    let snapshot = host.scan().unwrap();
    assert_eq!(snapshot.connection, connection);
    let paths: Vec<_> = snapshot.notes.iter().map(|note| &note.path).collect();
    assert_eq!(paths, ["second.md"]);
    assert!(host.read("first.md").is_err());

    host.disconnect().unwrap();
    assert_eq!(host.state().unwrap(), ConnectionState::Empty);
    assert_eq!(host.read("second.md").unwrap_err(), NO_VAULT);
}

#[test]
fn saving_through_the_host_refreshes_the_next_scan() {
    let vault = Fixture::new();
    vault.write("note.md", "Plain");
    let host = VaultHost::new();
    host.connect_root(&vault.0.to_string_lossy()).unwrap();
    host.scan().unwrap();
    let document = host.read("note.md").unwrap();
    host.save("note.md", "[[Other]]", &document.revision)
        .unwrap();
    assert_eq!(host.scan().unwrap().notes[0].links[0].target, "Other");
}
