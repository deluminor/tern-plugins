use super::super::*;
use super::Fixture;
use std::path::Path;

#[test]
fn markdown_extensions_are_case_insensitive() {
    for path in ["note.md", "note.MD", "note.markdown", "note.Markdown"] {
        assert!(paths::is_markdown(Path::new(path)), "{path}");
    }
    for path in ["note.txt", "note.md.png", "markdown", "note"] {
        assert!(!paths::is_markdown(Path::new(path)), "{path}");
    }
}

#[test]
fn paths_reject_traversal_hidden_and_absolute_paths() {
    let fixture = Fixture::new();
    fixture.write("folder/note.md", "Note");
    fixture.write(".obsidian/config.md", "Hidden");
    fixture.write("folder/.trash/old.md", "Hidden");
    for path in [
        "../escape.md",
        "/outside.md",
        "folder/../../escape.md",
        "folder/../note.md",
        "./folder/note.md",
        ".obsidian/config.md",
        "folder/.trash/old.md",
        "folder\\note.md",
        "",
    ] {
        assert!(paths::resolve(&fixture.0, path).is_err(), "{path}");
    }
    assert!(paths::resolve(&fixture.0, "folder/note.md")
        .unwrap()
        .starts_with(&fixture.0));
}

#[test]
fn connect_expands_home_and_names_the_vault_by_its_folder() {
    let vault = Fixture::new();
    let host = VaultHost::new();
    let connection = host.connect_root(&vault.0.to_string_lossy()).unwrap();
    assert_eq!(
        connection.name,
        vault.0.file_name().unwrap().to_string_lossy()
    );
    assert!(host
        .connect_root(&format!("{}/../x", vault.0.display()))
        .is_err());
    if let Ok(home) = std::env::var("HOME") {
        assert_eq!(
            paths::expand_home("~/notes"),
            Path::new(&home).join("notes")
        );
    }
}

#[cfg(unix)]
mod symlinks {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn linked_directories_and_roots_are_rejected() {
        let fixture = Fixture::new();
        let outside = Fixture::new();
        outside.write("secret.md", "Secret");
        symlink(&outside.0, fixture.0.join("linked")).unwrap();
        assert!(paths::resolve(&fixture.0, "linked/secret.md").is_err());
        assert!(paths::validate_root(&fixture.0.join("linked")).is_err());
    }

    #[test]
    fn linked_files_are_rejected_wherever_they_point() {
        let fixture = Fixture::new();
        let outside = Fixture::new();
        outside.write("secret.md", "Secret");
        fixture.write("real.md", "Real");
        symlink(outside.0.join("secret.md"), fixture.0.join("out.md")).unwrap();
        symlink(fixture.0.join("real.md"), fixture.0.join("in.md")).unwrap();
        symlink(fixture.0.join("out.md"), fixture.0.join("chain.md")).unwrap();
        symlink(fixture.0.join("chain.md"), fixture.0.join("chain2.md")).unwrap();
        for path in ["out.md", "in.md", "chain.md", "chain2.md"] {
            assert!(paths::resolve(&fixture.0, path).is_err(), "{path}");
            assert!(documents::read(&fixture.0, path).is_err(), "{path}");
        }
    }

    #[test]
    fn a_link_swapped_in_after_resolve_is_not_followed() {
        let fixture = Fixture::new();
        let outside = Fixture::new();
        outside.write("secret.md", "Secret");
        fixture.write("note.md", "Note");
        let resolved = paths::resolve(&fixture.0, "note.md").unwrap();
        std::fs::remove_file(&resolved).unwrap();
        symlink(outside.0.join("secret.md"), &resolved).unwrap();
        assert!(matches!(
            paths::read_regular(&resolved, 1024),
            Err(paths::ReadError::Io(_))
        ));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_directory_swapped_for_a_link_after_resolve_is_not_followed() {
        let fixture = Fixture::new();
        let outside = Fixture::new();
        outside.write("secret.md", "Secret");
        fixture.write("dir/note.md", "Note");
        let resolved = paths::resolve(&fixture.0, "dir/note.md").unwrap();
        std::fs::remove_dir_all(fixture.0.join("dir")).unwrap();
        symlink(&outside.0, fixture.0.join("dir")).unwrap();
        assert!(matches!(
            paths::read_regular(&resolved.with_file_name("secret.md"), 1024),
            Err(paths::ReadError::Io(_))
        ));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn saves_never_create_their_temporary_file_through_a_linked_folder() {
        let fixture = Fixture::new();
        let outside = Fixture::new();
        symlink(&outside.0, fixture.0.join("linked")).unwrap();
        let destination = fixture.0.join("linked/note.md");
        assert!(documents::atomic_write(&destination, b"x", || Ok(())).is_err());
        assert_eq!(std::fs::read_dir(&outside.0).unwrap().count(), 0);
    }

    #[test]
    fn a_fifo_is_not_a_regular_file() {
        let fixture = Fixture::new();
        let fifo = fixture.0.join("pipe.md");
        let name = std::ffi::CString::new(fifo.to_string_lossy().as_bytes()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0);
        assert_eq!(
            paths::read_regular(&fifo, 1024),
            Err(paths::ReadError::NotRegular)
        );
    }
}
