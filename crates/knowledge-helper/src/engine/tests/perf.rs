use super::super::*;
use super::Fixture;
use std::time::{Duration, Instant};

const NOTES: usize = 5_000;

fn generated_vault() -> Fixture {
    let fixture = Fixture::new();
    for index in 0..NOTES {
        let body = format!(
            "---\ntags: [t{}]\n---\n# Note {index}\n[[n{}]] [[n{}]] text text text\n- [ ] task\n",
            index % 50,
            (index + 1) % NOTES,
            (index * 7) % NOTES
        );
        fixture.write(&format!("f{}/n{index}.md", index % 100), &body);
    }
    fixture
}

fn timed_scan(host: &VaultHost) -> (Duration, VaultSnapshot) {
    let started = Instant::now();
    let snapshot = host.scan().unwrap();
    (started.elapsed(), snapshot)
}

#[test]
fn five_thousand_notes_scan_within_the_budget() {
    let fixture = generated_vault();
    let host = VaultHost::new();
    host.connect_root(&fixture.0.to_string_lossy()).unwrap();
    let (elapsed, snapshot) = timed_scan(&host);
    assert_eq!(snapshot.notes.len(), NOTES);
    assert!(!snapshot.truncated);
    let budget = if cfg!(debug_assertions) {
        Duration::from_secs(20)
    } else {
        Duration::from_secs(2)
    };
    assert!(elapsed <= budget, "scan took {elapsed:?}");
}

#[test]
#[ignore = "benchmark; run with --release -- --ignored --nocapture"]
fn bench_scan_cold_and_warm() {
    let fixture = generated_vault();
    let host = VaultHost::new();
    host.connect_root(&fixture.0.to_string_lossy()).unwrap();
    let (cold, _) = timed_scan(&host);
    let (warm, _) = timed_scan(&host);
    println!("scan {NOTES} notes: cold {cold:?}, warm {warm:?}");
}
