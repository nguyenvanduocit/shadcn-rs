# FAIL — FIELD-REC round 1

## IMPORTANT · systemic · A caught cleanup panic changes the primary panic’s signature

The same click handler panicked at the same source line in both sessions. When its destructor caught an integer overflow during unwinding, the retained report attributed the click failure to Rust’s iterator implementation. The two sessions therefore count toward different issues.

The hook unconditionally replaces the pending metadata at `crates/gui/src/field.rs:972`. The destructor runs before the outer catch at `crates/gui/src/engine/turn.rs:579` returns. When the arbiter accepts the primary payload at `crates/gui/src/engine/turn.rs:601`, it takes the latest hook record at `crates/gui/src/field.rs:984`. The signature hashes that record’s source file at `crates/gui/src/field.rs:598`. The root cause is that the arbiter retains the first escaping payload while its metadata comes from a separate, last-writer-wins slot.

### Reproducer

Run `cargo test -p gui --test repro_fx1 -- --nocapture`, then repeat with `GUI_COLD_CHECK=1`. The debug test profile checks arithmetic overflow. The test reads the files retained by two actual offscreen windows.

```rust
use std::{fs, path::PathBuf, time::{Duration, Instant}};
use gui::{div, field::FieldConfig, prelude::*};
use gui::compositor::input_log::Event;

struct Cleanup(bool);
impl Drop for Cleanup {
    fn drop(&mut self) {
        if self.0 {
            let _ = std::panic::catch_unwind(|| {
                let values = std::hint::black_box([255u8, 1]);
                std::hint::black_box(values.into_iter().sum::<u8>());
            });
        }
    }
}

fn signature(nested: bool) -> String {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target")
        .join(format!("fx1-{}-{nested}", std::process::id()));
    let mut app = gui::offscreen(move || move || div().size(100.0).on_click(move |_| {
        let _cleanup = Cleanup(nested);
        panic!("primary");
    }).into_element(), gui::RunOptions {
        field: Some(FieldConfig::new(&dir, gui::field::app!())),
        ..Default::default()
    }, (100,100), 1.0, Duration::from_millis(16)).unwrap();
    let start = Instant::now();
    while app.presented().commit == 0 {
        assert!(start.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(5));
    }
    app.send(Event::Moved(10.0,10.0));
    app.send(Event::Primary(true));
    app.send(Event::Primary(false));
    drop(app);
    let path = fs::read_dir(&dir).unwrap().flatten().map(|e| e.path())
        .find(|p| p.extension().is_some_and(|s| s == "log")).unwrap();
    let log = fs::read_to_string(path).unwrap();
    fs::remove_dir_all(dir).unwrap();
    let incident = log.lines().find(|s| s.contains(" incident panic ")).unwrap();
    println!("{incident}");
    incident.split_whitespace().nth(3).unwrap().to_owned()
}

#[test]
fn cleanup_preserves_primary_signature() {
    assert_eq!(signature(false), signature(true));
}
```

Plain run, relevant output

```text
168.778000 incident panic 6ffbc6d8978f1a12 frame 1 site Click phase idle location "crates/gui/tests/repro_fx1.rs:22"
718.750500 incident panic ba8dba36ace4828a frame 1 site Click phase idle location "/rustc/58cf8f9c35b355199727627d07ae34a4e2846d67/library/core/src/iter/traits/accum.rs:206"
assertion `left == right` failed
  left: "6ffbc6d8978f1a12"
 right: "ba8dba36ace4828a"
test cleanup_preserves_primary_signature ... FAILED
```

Cold run, relevant output

```text
165.750209 incident panic 6ffbc6d8978f1a12 frame 1 site Click phase idle location "crates/gui/tests/repro_fx1.rs:22"
714.867625 incident panic ba8dba36ace4828a frame 1 site Click phase idle location "/rustc/58cf8f9c35b355199727627d07ae34a4e2846d67/library/core/src/iter/traits/accum.rs:206"
assertion `left == right` failed
  left: "6ffbc6d8978f1a12"
 right: "ba8dba36ace4828a"
test cleanup_preserves_primary_signature ... FAILED
```

## PLAUSIBLE · systemic · Queue overflow can erase the only incident

Incident records share the lossy input queue (`field.rs:165`, `field.rs:765`). If the sole incident arrives while the queue is full, only the lossy flag survives. On clean shutdown, reconciliation deletes sessions with an empty incident map (`field.rs:532`), so the signature and its session count can both disappear. The full-channel unit test enqueues the incident first and drops a pointer move. The inverse ordering needs private API.

Unit test for the existing `field::tests` module (not run: needs private API)

```rust
#[test]
fn only_incident_arrives_while_queue_is_full() {
    let (config, header) = fixture("full-incident");
    let dir = config.directory.clone();
    fs::create_dir_all(&dir).unwrap();
    let (_, mut file) = new_session(&dir).unwrap();
    write_header(&config, &header, UNIX_EPOCH, &mut file).unwrap();
    let (tx, rx) = mpsc::sync_channel(1);
    let lossy = Arc::new(AtomicBool::new(false));
    let sender = Sender { tx, lossy: lossy.clone(), wall: UNIX_EPOCH, full_content: false };
    let now = Instant::now();
    sender.send(now, Line::Event(Event::Moved(1.0, 2.0)));
    sender.send(now, Line::Incident(Incident::new("hang", "frame", "layout", None, [None; 3], 1)));
    let worker = std::thread::spawn(move || write_session(&config, file, &rx, now, &lossy, CAP));
    sender.tx.send((now, Line::Finish)).unwrap();
    worker.join().unwrap().unwrap();
    let reports = logs(&dir);
    fs::remove_dir_all(dir).unwrap();
    assert!(reports.iter().any(|r| r.contains(" incident hang ")));
}
```

The existing field_log and field_incidents suites passed all eight tests in both modes. The library filter `field` passed 45 tests in each mode. The temporary integration repro was deleted.

## Independent follow-up, fx2

**Verdict: FAIL.** This pass reproduced an index error and a boundary-order error. The earlier panic-signature finding and queue-overflow analysis are retained above.

### IMPORTANT · systemic · The build header can create a phantom incident

An app with the valid build name `incident` creates an index row with signature `-` even when it never reports an incident. The session is retained and counts toward the two-session quota for that phantom signature. Real reports from this app also carry that index hit and can be evicted under its quota. Failure class 15. The root cause is that reconciliation identifies a record by its second word without distinguishing body records from header fields.

1. `crates/gui/src/field.rs:264` writes `build incident 1.0.0 -` for this build.
2. `crates/gui/src/field.rs:482` splits every line, and line 484 accepts the header's second word as the record kind. The commit field becomes the signature.
3. `crates/gui/src/field.rs:529` preserves the clean session because the resulting hit map is populated. Lines 534–544 add its hit to the index and publish the report. Line 446 applies the per-signature retention cap to that hit.

### IMPORTANT · architectural · Queued input can overtake the focus-time settings record

The UI consumes the settings inside the focus turn before it handles the next IME event. Under backlog, the file records the focus event, the next IME event, then the settings. That changes the recorded boundary order even when the channel is unsaturated. The root cause is that the UI records settings at consumption time while the render thread records later input at forwarding time, and the settings line carries no marker tying it to the focus event.

1. `crates/gui/src/compositor/thread.rs:1341` logs focus before forwarding it, and line 1288 records subsequent input before forwarding that input.
2. `crates/gui/src/window.rs:833` dispatches the focus turn on the UI thread. `crates/gui/src/app.rs:1932` reads the settings synchronously and line 1933 hands them to `crates/gui/src/field.rs:832`, which enqueues a separate event.
3. `crates/gui/src/compositor/input_log.rs:409` preserves the resulting file order in the parsed events. The repro holds the UI in setup until the later input is on disk, then releases it to consume focus.

### Reproducers for both findings

Run `cargo test -p gui --test repro_fx2 -- --nocapture --test-threads=1` plain and with `GUI_COLD_CHECK=1`. Full contents of the temporary test file follow.

```rust
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use gui::compositor::input_log::{Event, Told};
use gui::field::{App, FieldConfig};
use gui::{RunOptions, div, prelude::*};

fn directory(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(format!("repro-fx2-{name}-{}", std::process::id()))
}

fn read_session(dir: &Path, extension: &str) -> Option<String> {
    let file = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.extension().is_some_and(|ext| ext == extension))?;
    Some(fs::read_to_string(file).unwrap())
}

#[test]
fn a_build_name_is_not_an_incident() {
    let dir = directory("build");
    let app = gui::offscreen(
        || || div().size(100.0).into_element(),
        RunOptions {
            field: Some(FieldConfig::new(&dir, App {
                name: "incident",
                version: "1.0.0",
                commit: None,
            })),
            ..RunOptions::default()
        },
        (100, 100),
        1.0,
        Duration::from_millis(16),
    ).unwrap();
    drop(app);
    let index = fs::read_to_string(dir.join("index.tsv")).unwrap_or_default();
    let report = read_session(&dir, "log").unwrap_or_default();
    fs::remove_dir_all(dir).unwrap();
    for line in report.lines().filter(|line| line.starts_with("build ") || line.contains(" incident ")) {
        println!("report: {line}");
    }
    for line in index.lines().filter(|line| line.starts_with("signature\t")) {
        println!("index: {line}");
    }
    assert!(!index.lines().any(|line| line.starts_with("signature\t-\t")),
        "the build header counted as an incident with the absent commit as its signature");
}

#[test]
fn focus_settings_keep_their_place_in_the_input_order() {
    let dir = directory("settings");
    let (release, blocked) = mpsc::channel::<()>();
    let mut app = gui::offscreen(
        move || {
            let _ = blocked.recv_timeout(Duration::from_secs(10));
            || div().size(100.0).into_element()
        },
        RunOptions {
            field: Some(FieldConfig::new(&dir, gui::field::app!())),
            ..RunOptions::default()
        },
        (100, 100),
        1.0,
        Duration::from_millis(16),
    ).unwrap();
    app.send(Event::Told(Told::Focused));
    app.send(Event::Commit("test input".to_owned()));
    let deadline = Instant::now() + Duration::from_secs(5);
    let wait_for = |word: &str| {
        while Instant::now() < deadline {
            if let Some(log) = read_session(&dir, "active")
                && log.lines().any(|line| line.contains(word))
            {
                return Some(log);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        None
    };
    let queued = wait_for(" commit \"aaaa aaaaa\"");
    release.send(()).unwrap();
    let observed = wait_for(" settings ");
    drop(app);
    fs::remove_dir_all(dir).unwrap();
    assert!(queued.is_some(), "the input should be on disk while the UI is still in setup");
    let observed = observed.expect("focus-time settings");
    let lines: Vec<_> = observed.lines().filter(|line| {
        line.ends_with(" focus") || line.contains(" settings ") || line.contains(" commit \"")
    }).collect();
    println!("boundary order: {lines:?}");
    assert_eq!(lines.len(), 3);
    assert!(lines[1].contains(" settings "), "the UI consumes focus settings before the subsequent IME commit");
}
```

Plain output, relevant lines

```text
report: build incident 1.0.0 -
index: signature	-	1	1
the build header counted as an incident with the absent commit as its signature
boundary order: ["362.557542 focus", "362.561542 commit \"aaaa aaaaa\"", "666.943583 settings 1 0 - - 1"]
the UI consumes focus settings before the subsequent IME commit
test result: FAILED. 0 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out
```

Cold output, relevant lines

```text
report: build incident 1.0.0 -
index: signature	-	1	1
the build header counted as an incident with the absent commit as its signature
boundary order: ["296.016500 focus", "296.020417 commit \"aaaa aaaaa\"", "603.197709 settings 1 0 - - 1"]
the UI consumes focus settings before the subsequent IME commit
test result: FAILED. 0 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out
```

### PLAUSIBLE · minor · The allocation test misses new live frame work

`crates/gui/tests/field_log.rs:124` compares a no-op loop to `crates/gui/src/field.rs:1039` calling recording helpers on a default `FrameReport`. It covers the helpers' empty steady-report path. It cannot detect an allocation added in the surrounding live UI frame path, and does not observe whether an off session spawned a writer. Its zero-allocation assertion can still pass if digest staging is removed. The live digest test independently requires frame observations.

### NIT · minor · Redaction tests can pass if the recorder omits keys or clipboard reads

`crates/gui/tests/field_log.rs:91` checks that generated text is absent. It checks retained IME counts and masked chrome and accessibility values at lines 98–120, but does not assert a retained masked key event. The round-trip fixture supplies a literal paste line at line 157, so it does not exercise `crates/gui/src/clipboard.rs:41` reaching the recorder. The full-content mutation catches a general redaction bypass but does not distinguish these cases.

### OUT-OF-SCOPE

Applying captured settings during app replay is FIELD-REPLAY work. The recorder's ordering failure above is within FIELD-REC.

### Verification

- `cargo test -p gui --test field_log` and `cargo test -p gui --test field_incidents` each passed 4 tests per mode. `cargo test -p gui --lib field` passed 45 per mode, including the stopped-consumer saturation check. The recorder's active send path uses `try_send`; the join is in platform/offscreen shutdown.
- The redaction referee with `GUI_TEST_SKIP_FIELD_REDACTION=1` failed in both modes at `field_log.rs:92` with `a generated secret reached the file`. The live layout-write variant and its equal-run comparison passed in both modes. No production source was edited to run a mutation.
- The temporary `crates/gui/tests/repro_fx2.rs` was deleted.

## r2 verify

**PASS** for C1, C2 and C3. Each temporary integration test ran once plain and once with `GUI_COLD_CHECK=1`.

| Item | Verdict | Test output (plain / cold) | Implementation and engineer regression coverage |
| --- | --- | --- | --- |
| C1 | FIXED | `cleanup_preserves_primary_signature ... ok` / `ok` | The arbiter retrieves hook metadata matching the caught payload. The QA test observed the click-handler source file and the same signature with and without the caught cleanup overflow. The engineer’s `panic_signature_survives_a_line_shift` checks signature equality across those two cases. |
| C2 | FIXED | `a_build_name_is_not_an_incident ... ok` / `ok` | Reconciliation requires a finite timestamp and a 16-digit hexadecimal incident signature. A clean app named `incident` left no retained log or phantom signature row. The engineer’s `header_tokens_cannot_create_an_incident` checks the retention outcome for that name. |
| C3 | FIXED | `focus_settings_keep_their_place_in_the_input_order ... ok` / `ok` | The UI inbox orders input records with dispatch, and focus records settings during its turn. The QA test held setup through input forwarding and read focus, settings, then IME commit from disk. The engineer’s `queued_input_follows_the_focus_settings_read` checks that same order in the parsed log under backlog. |
