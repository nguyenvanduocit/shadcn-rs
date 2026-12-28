# Record an app session

Pass a local directory and the calling crate's build identity to `gui::run`.

```rust
let options = gui::RunOptions {
    field: Some(gui::field::FieldConfig::new("field-reports", gui::field::app!())),
    ..Default::default()
};
gui::run("My app", setup, options);
```

For a developer run, set `GUI_FIELD=field-reports` to enable recording through the environment. Set `APP_COMMIT` at build time to include the app's commit in the report. The recorder keeps incident reports and an `index.tsv` with cumulative counts. It redacts typed content, window titles, and clipboard text by default. Use `.with_full_content()` when your testers consent to capturing content verbatim.

Close the window normally to seal the report. An unexplained missing trailer can be recovered as an abort on the next open, so close the window before ending an app with `process::exit`.

iOS ends an app it has suspended without telling it. The report therefore gets a `background` line when the app leaves
the screen and a `foreground` line when it returns. A report with no clean end whose last such line is `background`
ended without a verdict: it is neither clean nor an abort, and its other incidents are kept. A crash while the app runs in the
background, during a call or with audio playing, is not reported.

In a release build the engine revision comes from the Git checkout of `gui`. For a debug build or a source archive,
set `GUI_COMMIT` at build time.
The revision identifies the base commit. Local edits are not included. A build with neither source of revision
reports `-`. The field header and the Datadog session use the same value.

For a custom router, call `gui::profile::page("Thread")` in the window's turn when the route opens and
`gui::profile::page_clear()` when it closes. Use only static route names. Tabs, sidebars and message scroller
providers claim automatic pages for their mounted scopes. The outermost claim wins, with the app's explicit
route taking precedence. A window with no route or claim has page `-`.

## Replay

To record the docs app, run `GUI_FIELD=field-reports cargo run --release -p shadcn --example docs`, interact with a form, and close the window. Use the same docs executable when replaying its report.

Run the same build on a machine with the same fonts and locale.

```sh
GUI_REPLAY=field-reports/session.log ./my-app
GUI_REPLAY=field-reports/session.log GUI_REPLAY_TO=min:minimized.log ./my-app
```

Replay prints `clean`, the reproduced incident signature and line, the first diverging frame and reason, or a `hung` or `starved` outcome. The watchdog checks for progress in setup, input turns and mail. The app stall window is ten seconds plus four times the longest timing incident in the log, and engine stalls have a 120-second backstop. An unresolved minimization trial is retried once in a fresh process. A second unresolved result exits with status 2 before creating output files. The in-process Rust API requires an owned setup and can report a timeout while a stalled callback is still on its detached UI thread. Run replay in a dedicated process when the app also has a live session. Replay installs the recorded origin for the process while it runs. Timing diagnostics do not select the replay target. Field digests check counts. A mismatch due only to different text widths or state with the same counts can go undetected. Jobs run again and the replay waits for them at the recorded addresses. Keep I/O outside view code, and use `gui::clock` and `gui::random` for deterministic time and randomness.

- `test:path.rs` writes a minimized `.log` and a Rust module. Include the module with `#[path = "path.rs"] mod regression;` beside the same `setup` function the app uses. If the app keeps its setup in another module, import it into the parent module.
- `seed:path.log` writes a minimized log for a generator corpus. This repository reads dispatch and list-window inputs from `crates/gui/tests/corpus/`.
- `bench:path.log` exports the recorded workload. Run it with `GUI_REPLAY=path.log GUI_REPLAY_BENCH=1 ./my-app` to print frame p95 and allocations when the app uses `gui::heap::COUNTING`.

The export targets must be new files. A `# timed` prefix means the recorded schedule was needed for minimization.

## Check app code

Run Clippy with `-D clippy::disallowed_methods`. Add the following entries to your app's `clippy.toml`, merging them with any existing list.

```toml
disallowed-methods = [
    { path = "std::time::Instant::now", reason = "Use gui::clock for replayable time" },
    { path = "std::time::SystemTime::now", reason = "Use gui::clock::wall_time" },
    { path = "std::thread::spawn", reason = "work off the UI thread goes through gui::spawn: owned by its scope, cancelled with it, never started in a check (ADR-0026, ADR-0028)" },
    { path = "std::thread::Builder::spawn", reason = "work off the UI thread goes through gui::spawn (ADR-0028)" },
    { path = "std::thread::Builder::spawn_scoped", reason = "work off the UI thread goes through gui::spawn (ADR-0028)" },
    { path = "std::thread::scope", reason = "work off the UI thread goes through gui::spawn (ADR-0028)" },
    { path = "std::fs::read", reason = "file I/O is an app's, through a port it makes (ADR-0028)" },
    { path = "std::fs::read_to_string", reason = "file I/O is an app's, through a port it makes (ADR-0028)" },
    { path = "std::fs::read_dir", reason = "file I/O is an app's, through a port it makes (ADR-0028)" },
    { path = "std::fs::write", reason = "file I/O is an app's, through a port it makes (ADR-0028)" },
    { path = "std::fs::copy", reason = "file I/O is an app's, through a port it makes (ADR-0028)" },
    { path = "std::fs::rename", reason = "file I/O is an app's, through a port it makes (ADR-0028)" },
    { path = "std::fs::remove_file", reason = "file I/O is an app's, through a port it makes (ADR-0028)" },
    { path = "std::fs::remove_dir", reason = "file I/O is an app's, through a port it makes (ADR-0028)" },
    { path = "std::fs::remove_dir_all", reason = "file I/O is an app's, through a port it makes (ADR-0028)" },
    { path = "std::fs::create_dir", reason = "file I/O is an app's, through a port it makes (ADR-0028)" },
    { path = "std::fs::create_dir_all", reason = "file I/O is an app's, through a port it makes (ADR-0028)" },
    { path = "std::fs::metadata", reason = "file I/O is an app's, through a port it makes (ADR-0028)" },
    { path = "std::fs::symlink_metadata", reason = "file I/O is an app's, through a port it makes (ADR-0028)" },
    { path = "std::fs::exists", reason = "file I/O is an app's, through a port it makes (ADR-0028)" },
    { path = "std::fs::canonicalize", reason = "file I/O is an app's, through a port it makes (ADR-0028)" },
    { path = "std::fs::read_link", reason = "file I/O is an app's, through a port it makes (ADR-0028)" },
    { path = "std::fs::hard_link", reason = "file I/O is an app's, through a port it makes (ADR-0028)" },
    { path = "std::fs::soft_link", reason = "file I/O is an app's, through a port it makes (ADR-0028)" },
    { path = "std::fs::set_permissions", reason = "file I/O is an app's, through a port it makes (ADR-0028)" },
    { path = "std::os::unix::fs::symlink", reason = "file I/O is an app's, through a port it makes (ADR-0028)" },
    { path = "std::path::Path::exists", reason = "file I/O is an app's, through a port it makes (ADR-0028)" },
    { path = "std::path::Path::try_exists", reason = "file I/O is an app's, through a port it makes (ADR-0028)" },
    { path = "std::path::Path::is_file", reason = "file I/O is an app's, through a port it makes (ADR-0028)" },
    { path = "std::path::Path::is_dir", reason = "file I/O is an app's, through a port it makes (ADR-0028)" },
    { path = "std::path::Path::is_symlink", reason = "file I/O is an app's, through a port it makes (ADR-0028)" },
    { path = "std::path::Path::metadata", reason = "file I/O is an app's, through a port it makes (ADR-0028)" },
    { path = "std::path::Path::symlink_metadata", reason = "file I/O is an app's, through a port it makes (ADR-0028)" },
    { path = "std::path::Path::canonicalize", reason = "file I/O is an app's, through a port it makes (ADR-0028)" },
    { path = "std::path::Path::read_link", reason = "file I/O is an app's, through a port it makes (ADR-0028)" },
    { path = "std::path::Path::read_dir", reason = "file I/O is an app's, through a port it makes (ADR-0028)" },
    { path = "std::fs::File::open", reason = "file I/O is an app's, through a port it makes (ADR-0028)" },
    { path = "std::fs::File::create", reason = "file I/O is an app's, through a port it makes (ADR-0028)" },
    { path = "std::fs::OpenOptions::new", reason = "file I/O is an app's, through a port it makes (ADR-0028)" },
    { path = "std::process::Command::new", reason = "a process is an app's, through a port it makes (ADR-0028)" },
    { path = "std::process::exit", reason = "a component never ends the process (ADR-0028)" },
]
```

## Share a report

Review the `.log` for anything you want to keep private. Share the file with the maintainer of the app along with the app build, platform, and what you did. The app maintainer can attach the replay result and a minimized log when filing an engine issue. Recording writes files locally and leaves delivery to the app author. An app that enables the optional [gui-telemetry](../crates/gui-telemetry/README.md) crate sends the incident lines, without user content, to the Datadog whose client token it is given. To merge report directories in this repository, run `python3 tools/field.py triage <dir> ...`. The table retains previous rows and merges cumulative counters per report directory. When marking a row `fixed`, record the release in its `fixed build` column as `my-app@2.1.0`. A report from a strictly later numeric version of that app can mark it `regressed`. A recurrence without build-order evidence is `seen-again`.
