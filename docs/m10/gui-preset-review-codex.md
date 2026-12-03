# GUI-PRESET independent Codex review, round 1

**Verdict — three IMPORTANT findings.** Each reproduced both plain and with `GUI_COLD_CHECK=1` using `cargo test --locked -p gui --test repro_preset_codex`. The temporary integration test was removed.

1. **Grouping corner setters into a preset changes the rendered shape (class 6).** Start with `div().shape(move || shape)` where `shape` is a `Superellipse` with `k = 3`. Append `.radius_top(3.0).radius_bottom(4.0)` on one copy and apply those same two setters as a preset on the other. Replay each div’s bindings onto its fixed style. Both produced the requested four radii. Only the inline version preserved the superellipse. The preset produced `Rounded`. The radius setters preserve the existing curve, but their field union covers every field declared for `shape`. Installing the preset therefore removes the bound shape before either setter can read it. See `styled.rs:219–226`, `value.rs:1145`, `value.rs:1188` and `Bindings::push` / `owned`. The six height-order cases pass on this broken implementation because height fully replaces its prior value. Add the inline-versus-grouped comparison to the ownership generator.

2. **Disposing a nested preset’s provider rolls a mounted row back to an older height (classes 3/19).** Create a scoped inner height preset at 14 and an outer preset with `s.preset(&inner).width(move || width.get())`. Mount a row with the outer preset. Switch height to 28 and settle. The row measures 28. Dispose the inner scope, change only the outer width, and settle. The row now measures 14. During outer evaluation, `BoundWrite::resolve` calls `PresetRead::get`, which calls `Group::with` and evaluates the inner definitions without publishing that version to the inner cell. After disposal, the same read returns the cell’s original version. See `value.rs:980`, `value.rs:1156` and `value/source.rs:942–955,969–971`. The direct-provider test passes because its row reads through `peek`. Cover disposal after a successful switch through a composed preset.

3. **A public fixed-style write on the preset builder succeeds and silently disappears.** Build `Preset::new(|mut s| { s.style_mut().opacity = 0.25; s })`, then evaluate `Style::default().preset(&p).opacity`. The result was 1.0. `Styled::style_mut` exposes the fixed style (`styled.rs:97`), `PresetStyle::style_and_bindings` returns its mutable style, and `Preset::new` consumes only the bindings (`value.rs:1131–1133,1143`). Preserve the write or make the unsupported operation unavailable on the builder.

## Probe results

- All seven supplied tests passed in each mode. For class 28, the fixed-row control and shared preset had identical mount and scroll binding counts. A switch added two for 61 mounted rows. Sixteen separately constructed presets counted sixteen getter evaluations.
- For classes 9 and 11/12, the seeded test checks row geometry across switches, visibility changes and keyed window edits. In a test-local copy, changing only the preset height getter to `h.get_untracked()` suppressed the wake without modifying engine code. Seed 187 failed in the cold comparator at frame 4 with a 24×12 live row and a 24×29 cold row.
- For class 13, I extended the 10,000-row workload to 201 evenly spaced window positions. Waiters equalled the mounted row count at every position and dropped to zero on teardown in both modes.
- For classes 1/2, the supplied fault test exercises both rejected evaluations, the forbidden signal write and recovery. A test-local variant that deliberately gave the second row height 99 during a fault failed the original held-geometry assertion with heights [20, 99]. For class 15, the leaving-row assertion checks geometry both while frozen and after revival.
- The initial compile failure established API absence. The behavioural evidence above comes from the implemented tests and the review probes.

## Round 2

**PASS.** All three round-1 repros were recreated and verified plain and with `GUI_COLD_CHECK=1`.

| Finding | Verdict | Observed result in both modes |
| --- | --- | --- |
| C1 · Grouped corner setters | FIXED | Grouped and inline setters both preserved the superellipse with `k = 3`, top radii 3 and bottom radii 4. |
| C2 · Nested provider disposal | FIXED | The mounted row measured 14 initially, 28 after the height switch, and 28 after disposing the inner provider and changing the outer width. |
| C3 · Raw builder mutation | FIXED | The original opacity write failed with E0599 at `s.style_mut()`. The permanent `compile_fail,E0599` example on `PresetStyle` in `crates/gui/src/value.rs` also passed under rustdoc. |

Cargo was queued on the shared build lock. I ran the repros with rustc against the checkout’s built debug gui library and ran the permanent doctest text directly with rustdoc. I removed the temporary repro sources and binary.
