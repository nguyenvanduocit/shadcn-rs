# shadcn-rs 0.1 release notes

Release candidate at `cfdb4d27`. See the [release report](m10/release-report.md) for qualification results.

App authors can compose styled shadcn controls for forms, navigation, overlays, tables and charts. Components run setup once. Signal bindings update individual nodes, typed layout slots size children, and windowed lists mount visible rows. The primitives crate provides unstyled interaction and focus behaviour. The gui crate supplies layout, input, drawing and accessibility. The public API snapshots cover all three crates.

## Recording a field report

The docs gallery is the sample app (D178). Run `cargo run --release -p shadcn --example docs` to explore the components and their source in a window.

Set `GUI_FIELD=field-reports` when launching the app, or pass `Some(gui::field::FieldConfig::new("field-reports", gui::field::app!()))` in `gui::RunOptions::field`. Set `APP_COMMIT` at build time to identify the revision. Reports stay in the chosen local directory. By default the recorder redacts typed text, clipboard text and window titles. Close the window normally to seal the report. Replay with `GUI_REPLAY=field-reports/session.log` using the same build, fonts and locale. [Recording and replay guide](field.md)

## Known issues and parked work

At qualification, 78 issues remain open and all are outside the release path. The four-page performance recheck (#178) and full visual audit (#213) are complete. Both full gallery runs scored 99/100 across 389 demos. The responsive field demo remains at 36.7. AttachmentDemo scores 99.9 against its 100.0 reference floor (#219). Other known visual gaps include input text alignment and scrollbars.

The benchmark baseline covers 85 pages. The same seven exceeded their steady commit allocation caps in both retained runs: chart, dialog, drawer, kbd, sonner, subagent and test-results. Terminal missed its cap only in the earlier pair. Its retained counts were 534 and 536 allocations against a cap of 540 (#250). Other open items include deep list coordinates, descendant scroll overflow, structural-edit costs, replay under load and field-report disk usage. Owners and reproduction evidence are in the [issue ledger](issues.tsv).

The guard lists parked work on devtools and reactive tracing (K4f, RTRACE), list structure and coordinates (K5, K5C, P12), layout (L2F, L3), measurements and reactive storage (V5–V8, V12), port rules and parity (S14R, S9, S9E). The qualification ledger also retained earlier family migration entries (K7, S8 and their family tasks, PORT-rest) and APP. D178 moved the sample flows into the docs gallery. After release, reports from real apps rank the backlog. [Milestone goals](m10/goals-2026-11-29.md)
