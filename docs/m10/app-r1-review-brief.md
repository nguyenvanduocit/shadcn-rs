You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library; crates gui ← primitives ← shadcn), uncommitted working tree.

STRICTLY READ-ONLY, with one exception for repro tests (below). Do not edit any other file, change git state, run cargo clean, or create extra target dirs. Disk is tight, so build only what you need. Other agents are editing crates/gui/src/component*, crates/gui/src/layout, crates/primitives/src/{select,tabs,listbox,roving,collection}.rs, crates/shadcn/src/** and crates/shadcn/examples/docs/** right now (tasks SLICE and S9B). If the build breaks briefly, wait and retry. Failures in those areas are not this round's.

EVIDENCE. No finding may rest on reasoning alone. Every IMPORTANT finding must carry:
1. The code path: file:line for each step of the state transition or ordering that breaks the invariant.
2. A repro test: a concrete test, given in full as a code block, with its inputs, the expected result and the actual result.
3. A run of that repro test, with the observed output pasted. The app's tests live in the example itself (crates/shadcn/examples/app/tests.rs, run by `cargo test -p shadcn --example app`). To run a repro, you may create ONE file `crates/shadcn/examples/app/repro_<your-tag>.rs`, add a single line `#[cfg(test)] mod repro_<your-tag>;` to crates/shadcn/examples/app/main.rs, run `cargo test -p shadcn --example app repro_<your-tag>`, paste the output, and then DELETE the file and remove that one line before you finish. Touch nothing else.
A finding without a repro test is at most PLAUSIBLE, never IMPORTANT. Performance findings need a measured number (a counter, a timing or an allocation count), not an estimate. Say so plainly when a repro did not reproduce; drop that finding.

SCOPE. This task's original scope is: an MVP sample app at crates/shadcn/examples/app, built only from shadcn components on the run-once model (sidebar layout; dashboard with cards and chart; form page with input, textarea, select, combobox, checkbox, radio, switch, slider, date picker, validation and submit; data page with a table over 100,000 rows with sort, filter and a row dialog; tabs; dropdown and context menus; a ⌘K command palette; toasts), each flow covered by a Scenario test passing plain and with GUI_COLD_CHECK=1, gaps filed as issues against the owning family, and author friction recorded in docs/m10/app-notes.md. Rank a finding IMPORTANT only if it is a real bug or real performance/allocation problem INSIDE that scope: an app flow that is broken or wrong for a user, a test that does not prove what it claims, a use of gui/primitives that replaces something shadcn already offers without being filed, a filed issue that is wrong or mis-owned in a way that loses it. Report library bugs found while using the app as OUT-OF-SCOPE with the owning family. Minor issues are NIT. Verdict is PASS when there are no IMPORTANT findings.

USER CODE (AGENTS.md "Threat model for user code"). App code that is wrong in ordinary ways is in scope: it panics, calls back into the engine, is disposed while running, or answers late. App code built to defeat the engine is not.

TEMPORARY CODE (AGENTS.md "Bridge rule"). A defect that exists only on the legacy render path, or only where the legacy and run-once paths meet (the shared mount, Waiting, the exit ghost, PathSeg chains, motion::inert), is OUT-OF-SCOPE with the note "bridge, K8", unless it blocks an app flow, corrupts state the run-once path reads, or fails a test.

CLASS. Tag every finding: systemic / architectural / long-term / minor. For each systemic or architectural finding, name the root cause in one line.

TINY NUMERIC DIFFERENCES are NIT unless they accumulate, break determinism (incremental vs cold) or flip a discrete outcome.

Review APP round 1 (first review). Files: crates/shadcn/examples/app/{main,shell,dashboard,form,data,palette,tests}.rs, the `[[example]] name = "app"` entry in crates/shadcn/Cargo.toml, docs/m10/app-notes.md, docs/issues.tsv rows filed by task APP (lines 107-117).

Claims:
1. `cargo run -p shadcn --example app` opens the window; `--smoke` walks the pages headless and exits 0.
2. Shell: sidebar navigation, breadcrumb, account dropdown, search button and ⌘K/Ctrl+K open the palette; toaster.
3. Dashboard: four cards, tabs (Overview with a bar chart, Activity with a context menu).
4. Form: all listed controls; hand-built date picker (no shadcn date picker, filed); validation on submit shows errors and a toast; a valid submit shows a success toast.
5. Data: 100,000 generated rows, sort by any column both ways, text filter, rows windowed (calls gui::list::virtual_each directly, filed as issue 107), row dialog closes by Escape and by a Close button.
6. 16 Scenario tests in tests.rs, all with check_cold(true), assertions read the frame (node text, layout, a11y state) not app signals; pass plain and with GUI_COLD_CHECK=1. Tests run serialized behind a mutex because parallel cold checks of the chart's GPU data chunk panic in wgpu (filed as issue 115, owner S8-content).
7. A deliberately broken sort was caught by data_table_sorts_by_column and data_table_windows_its_rows.
8. While a toast is up and nothing is focused, ⌘K is swallowed by the toaster layer (issue 114, K7-overlay); the palette test waits for the toast to leave.
9. Release timings (noisy, load ~17): opening the data page ~31 ms; full sort 4-9.5 ms and filter 1-1.6 ms on the UI thread.

Look for:
- Every class in docs/failure-classes.md this app touches (identity/keyed lists under sort and filter, presence of dialog/menu/toast, dispatch of keys and shortcuts, list window). Say which ones you probed.
- Do the tests prove their claims? Would each still fail if its flow broke (e.g. sort assertion only on rows that happen to be sorted anyway, filter checked only by count, toast "goes away" checked at a time it would anyway)? Are there flows from the scope without a real test (combobox typing, slider, date pick, Ctrl+K vs ⌘K, dropdown "Profile" navigation)?
- Is the mutex hiding an app bug rather than a library one? Is issue 115's owner right (it reads as gui chunk/GPU runtime, not shadcn content)?
- Places the app hand-builds from gui what shadcn offers, or uses primitives, without filing it.
- Run-once correctness: state made once in bodies; anything rebuilt on every navigation or keystroke that should not be; a 100,000-row Vec cloned per sort/filter/keystroke; work on the UI thread per keystroke that grows with row count.
- Panic paths: empty filter result, sort while filtered, dialog open while data changes, palette Enter with no results, rapid navigation.
- Whether the issues filed (rows 107-117) are accurate and owned by the right family.

You may run: `cargo test -p shadcn --example app` (plain and with GUI_COLD_CHECK=1), filtered by test name, and `cargo run -p shadcn --example app -- --smoke`. Do not run the workspace test suite.

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. Each important finding: class, code path (file:line), repro code, repro output. Confirm your repro file and the mod line are removed. Be concise.
