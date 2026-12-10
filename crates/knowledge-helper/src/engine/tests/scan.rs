use super::super::*;
use super::Fixture;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

fn run(fixture: &Fixture, limits: &ScanLimits) -> Result<VaultSnapshot, String> {
    scan::scan(
        fixture.connection(),
        &mut HashMap::new(),
        limits,
        &AtomicBool::new(false),
        &AtomicU64::new(0),
    )
}

fn scan_default(fixture: &Fixture) -> VaultSnapshot {
    run(fixture, &ScanLimits::default()).unwrap()
}

#[test]
fn scans_tree_notes_frontmatter_attachments_and_cache_changes() {
    let fixture = Fixture::new();
    fixture.write("folder/alpha.md", "---\naliases: [First, 'A, B']\ntags:\n  - research\n  - nested/tag\n---\n[[Beta#Heading|label]] [Beta](../beta.md#heading) ![[image.png]]");
    fixture.write("beta.md", "Beta");
    fixture.write("image.png", "image");
    fixture.write(".obsidian/secret.md", "Hidden");
    let limits = ScanLimits::default();
    let mut cache = HashMap::new();
    let rescan = |cache: &mut HashMap<_, _>| {
        scan::scan(
            fixture.connection(),
            cache,
            &limits,
            &AtomicBool::new(false),
            &AtomicU64::new(0),
        )
        .unwrap()
    };
    let snapshot = rescan(&mut cache);
    assert_eq!(snapshot.entries.len(), 4);
    assert_eq!(snapshot.notes.len(), 2);
    assert!(!snapshot.truncated);
    let note = snapshot
        .notes
        .iter()
        .find(|note| note.path == "folder/alpha.md")
        .unwrap();
    assert_eq!(note.aliases, ["A, B", "First"]);
    assert!(note.tags.contains(&"nested/tag".into()));
    assert_eq!(note.links.len(), 3);

    fixture.write("beta.md", "[[Changed link]] and a longer document");
    let updated = rescan(&mut cache);
    let beta = updated.notes.iter().find(|note| note.path == "beta.md");
    assert_eq!(beta.unwrap().links[0].target, "Changed link");

    std::fs::remove_file(fixture.0.join("beta.md")).unwrap();
    rescan(&mut cache);
    assert!(!cache.contains_key("beta.md"));
}

#[test]
fn hidden_directories_and_files_are_never_indexed() {
    let fixture = Fixture::new();
    fixture.write("visible/note.md", "Visible");
    fixture.write("visible/.trash/old.md", "Old");
    fixture.write(".git/HEAD.md", "Head");
    fixture.write(".knowledge-1.tmp", "Temp");
    let snapshot = scan_default(&fixture);
    let paths: Vec<_> = snapshot.entries.iter().map(|entry| &entry.path).collect();
    assert_eq!(paths, ["visible", "visible/note.md"]);
}

#[test]
fn oversized_notes_make_the_scan_explicitly_incomplete() {
    let fixture = Fixture::new();
    fixture.write("big.md", "0123456789");
    let limits = ScanLimits {
        note_bytes: 9,
        ..ScanLimits::default()
    };
    let snapshot = run(&fixture, &limits).unwrap();
    assert!(snapshot.truncated);
    assert!(snapshot.notes.is_empty());
    assert_eq!(snapshot.entries.len(), 1);
    assert!(!snapshot.warnings.is_empty());
}

#[test]
fn entry_and_byte_limits_stop_the_scan_as_incomplete() {
    let fixture = Fixture::new();
    for index in 0..6 {
        fixture.write(&format!("n{index}.md"), "0123456789");
    }
    let entries = ScanLimits {
        entries: 2,
        ..ScanLimits::default()
    };
    let snapshot = run(&fixture, &entries).unwrap();
    assert!(snapshot.truncated);
    assert_eq!(snapshot.entries.len(), 2);

    let bytes = ScanLimits {
        total_bytes: 25,
        ..ScanLimits::default()
    };
    let snapshot = run(&fixture, &bytes).unwrap();
    assert!(snapshot.truncated);
    assert_eq!(snapshot.notes.len(), 3);
    assert!(snapshot
        .warnings
        .iter()
        .any(|warning| warning.contains("Scan limit")));
}

#[test]
fn warnings_are_capped() {
    let fixture = Fixture::new();
    for index in 0..5 {
        fixture.write(&format!("n{index}.md"), "too long");
    }
    let limits = ScanLimits {
        note_bytes: 1,
        warnings: 2,
        ..ScanLimits::default()
    };
    assert_eq!(run(&fixture, &limits).unwrap().warnings.len(), 2);
}

#[test]
fn pre_cancelled_scans_are_rejected_and_keep_the_cache() {
    let fixture = Fixture::new();
    fixture.write("a.md", "A");
    let limits = ScanLimits::default();
    let mut cache = HashMap::new();
    let progress = AtomicU64::new(0);
    scan::scan(
        fixture.connection(),
        &mut cache,
        &limits,
        &AtomicBool::new(false),
        &progress,
    )
    .unwrap();
    let error = scan::scan(
        fixture.connection(),
        &mut cache,
        &limits,
        &AtomicBool::new(true),
        &progress,
    );
    assert_eq!(error.unwrap_err(), scan::CANCELLED);
    assert!(cache.contains_key("a.md"));
}

#[test]
fn cancelling_a_running_scan_stops_it() {
    let fixture = Fixture::new();
    for index in 0..3000 {
        fixture.write(&format!("d{}/n{index}.md", index % 30), "[[x]]");
    }
    let host = VaultHost::new();
    host.connect_root(&fixture.0.to_string_lossy()).unwrap();
    let worker = host.clone();
    let job = std::thread::spawn(move || worker.scan());
    while host.scan_progress() == 0 && !job.is_finished() {
        std::thread::yield_now();
    }
    host.cancel().unwrap();
    assert_eq!(job.join().unwrap().unwrap_err(), scan::CANCELLED);
}

#[test]
fn scans_count_indexed_notes_as_they_go() {
    let fixture = Fixture::new();
    fixture.write("a.md", "A");
    fixture.write("dir/b.md", "B");
    fixture.write("image.png", "x");
    let progress = AtomicU64::new(0);
    scan::scan(
        fixture.connection(),
        &mut HashMap::new(),
        &ScanLimits::default(),
        &AtomicBool::new(false),
        &progress,
    )
    .unwrap();
    assert_eq!(progress.load(Ordering::Relaxed), 2);
}

#[cfg(unix)]
mod unix {
    use super::*;
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::{symlink, PermissionsExt};

    #[test]
    fn symbolic_links_inside_the_root_are_skipped_with_a_warning() {
        let fixture = Fixture::new();
        let outside = Fixture::new();
        outside.write("secret.md", "Secret");
        fixture.write("real.md", "Real");
        symlink(&outside.0, fixture.0.join("linked")).unwrap();
        symlink(outside.0.join("secret.md"), fixture.0.join("out.md")).unwrap();
        symlink(fixture.0.join("out.md"), fixture.0.join("chain.md")).unwrap();
        let snapshot = scan_default(&fixture);
        let paths: Vec<_> = snapshot.entries.iter().map(|entry| &entry.path).collect();
        assert_eq!(paths, ["real.md"]);
        let skipped = snapshot
            .warnings
            .iter()
            .filter(|warning| warning.contains("symbolic link"));
        assert_eq!(skipped.count(), 3);
        assert!(!snapshot.truncated);
    }

    #[test]
    fn non_utf8_names_are_skipped_with_a_warning() {
        let fixture = Fixture::new();
        fixture.write("ok.md", "Ok");
        let name = std::ffi::OsStr::from_bytes(b"bad-\xff.md");
        if std::fs::write(fixture.0.join(name), "x").is_err() {
            return;
        }
        let snapshot = scan_default(&fixture);
        assert_eq!(snapshot.notes.len(), 1);
        assert!(snapshot
            .warnings
            .iter()
            .any(|warning| warning.contains("non-UTF-8")));
    }

    #[test]
    fn unreadable_directories_make_the_index_incomplete() {
        let fixture = Fixture::new();
        fixture.write("ok.md", "Ok");
        fixture.write("locked/inside.md", "Inside");
        let locked = fixture.0.join("locked");
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
        let readable = std::fs::read_dir(&locked).is_ok();
        let snapshot = scan_default(&fixture);
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
        if readable {
            return;
        }
        assert!(snapshot.truncated);
        assert_eq!(snapshot.notes.len(), 1);
    }
}
