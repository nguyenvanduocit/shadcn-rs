# FIELD-SEND-C r1 — Codex findings (reviewer 08849092)

Verdict FAIL.

## IMPORTANT — failed suffix rewrite breaks at-least-once (systemic, class 42)

Root cause: the rewrite error path deletes the durable original before the unacknowledged suffix has another
durable copy.

1. After a successful prefix POST, the worker splits the group at `flight.sent` and asks the spool to persist the
   remaining records (worker.rs:1064, :1071).
2. The disk rewrite uses the ordinary write helper. If writing or renaming the temp file fails, the helper
   removes the original `.jsonl` and keeps the suffix in memory (spool.rs:460, :432, :440).
3. A 500 on the suffix clears the flight. Close then returns from the worker and drops the in-memory spool. The
   next session has no file to replay (worker.rs:1036, :570).

```rust
#[path = "support/intake.rs"]
mod local;
use gui_telemetry::{Config, Telemetry};
use std::{fs, path::PathBuf, time::Duration};

#[test]
fn suffix_survives_rewrite_failure_and_close() {
    let intake = local::Intake::start(&[202, 500]);
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("suffix-{}", std::process::id()));
    let spool = dir.join("spool");
    fs::create_dir_all(&spool).unwrap();
    let name = "0000000000001-feed-000001-o1001.jsonl";
    let body = "{}\n".repeat(1000) + "{\"id\":\"tail\"}\n";
    fs::write(spool.join(name), body).unwrap();
    // Simulate a failed write at the atomic replacement's temporary path.
    fs::create_dir(spool.join(format!("{name}.tmp"))).unwrap();
    let cfg = Config::new(gui::field::App::new("test", "1"), &dir)
        .client_token("test").rum_application("").endpoint(&intake.url)
        .interval(Duration::from_secs(3600)).enabled(true);
    let first = Telemetry::start(cfg.clone());
    intake.wait_for("retryable refusal", |r| r.iter().any(|g| g.status == 500));
    drop(first);
    let next = Telemetry::start(cfg);
    intake.wait_for("restart session", |r| r.iter().filter(|g| g.accepted())
        .flat_map(local::Got::logs).any(|v| v["session_id"] == next.session()));
    drop(next);
    let tails = intake.logs().iter().filter(|v| v["id"] == "tail").count();
    fs::remove_dir_all(dir).unwrap();
    assert_eq!(tails, 1, "accepted tail records across restart");
}
```

Observed: `left: 0, right: 1` (exit 101).

## PLAUSIBLE — a stale admission can roll the day ledger backward (systemic)

Each send captures its timestamp before acquiring the per-admission lock, and `take_day` resets usage on any day
mismatch. Across midnight, an older worker can overwrite a newer worker's full ledger with yesterday's date,
which allows a second full allocation today (worker.rs:839, spool.rs:323, :334). Repro, not run (needs private
API), for `spool::tests`:

```rust
#[test]
fn stale_worker_cannot_reopen_todays_budget() {
    let dir = folder("stale-day");
    let mut old = Spool::new(dir.clone(), "old".into(), SPOOL_BYTES);
    let mut new = Spool::new(dir, "new".into(), SPOOL_BYTES);
    let midnight = 2 * 86_400_000;
    assert!(new.take_day(midnight, usize::try_from(DAY_BYTES).unwrap()));
    old.take_day(midnight - 1, 1);
    assert!(!new.take_day(midnight + 1, 1));
}
```
