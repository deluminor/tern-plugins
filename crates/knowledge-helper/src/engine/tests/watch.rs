use super::super::watch::VaultWatcher;
use super::Fixture;
use std::time::{Duration, Instant};

fn settles(watcher: &VaultWatcher, within: Duration) -> bool {
    let deadline = Instant::now() + within;
    while Instant::now() < deadline {
        if watcher.changed() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    false
}

fn quiet(watcher: &VaultWatcher) -> bool {
    !settles(watcher, Duration::from_millis(900))
}

fn assert_detects_external_changes(fixture: &Fixture, watcher: &VaultWatcher) {
    let wait = Duration::from_secs(5);
    fixture.write("new.md", "created");
    assert!(settles(watcher, wait), "create");
    fixture.write("new.md", "modified and longer");
    assert!(settles(watcher, wait), "modify");
    std::fs::remove_file(fixture.0.join("new.md")).unwrap();
    assert!(settles(watcher, wait), "delete");
}

#[test]
fn native_events_report_external_changes_and_ignore_hidden_files() {
    let fixture = Fixture::new();
    fixture.write("existing.md", "x");
    let watcher = VaultWatcher::new(&fixture.0);
    std::thread::sleep(Duration::from_millis(200));
    while watcher.changed() {}

    fixture.write(".knowledge-0000.tmp", "temp");
    fixture.write(".obsidian/workspace.json", "{}");
    assert!(quiet(&watcher), "hidden paths must not count");

    assert_detects_external_changes(&fixture, &watcher);
}

#[test]
fn events_are_debounced_into_one_change() {
    let fixture = Fixture::new();
    let watcher = VaultWatcher::new(&fixture.0);
    std::thread::sleep(Duration::from_millis(200));
    while watcher.changed() {}
    if watcher.is_polling() {
        return;
    }
    for index in 0..5 {
        fixture.write(&format!("n{index}.md"), "x");
    }
    assert!(
        !watcher.changed(),
        "a burst is not reported before it settles"
    );
    assert!(settles(&watcher, Duration::from_secs(5)));
    assert!(quiet(&watcher));
}

#[test]
fn polling_fallback_detects_changes_by_fingerprint() {
    let fixture = Fixture::new();
    fixture.write("existing.md", "x");
    let watcher = VaultWatcher::poll(&fixture.0, Duration::from_millis(50));
    fixture.write(".knowledge-1.tmp", "temp");
    assert!(quiet(&watcher));
    assert_detects_external_changes(&fixture, &watcher);
}
