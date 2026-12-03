# shadcn-rs 0.2 release notes

## 0.2.1

This release changes documentation only. The code is the same as `v0.2.0`.

- **Vega, not new-york-v4.** Vega is the style and the reference (ADR-0022). The README, the shadcn crate's
  README, the site and the component pages' source links now say so. Only `VEGA` ships so far. `Design` holds every
  value that the eight shadcn styles need.
- **The porting guide describes the run-once engine.** It covers run-once bodies, bindings,
  `show`/`each`/`dynamic_view`, `Theme` and `Design` read inside bindings, typed layout, typed parts, and
  `gui::clock`/`gui::random`. It no longer describes the deleted render path.
- **The examples compile against the current API.** This covers the first-window example on the Installation page and
  the token example on the Theming page.
- **Proving and checking.** The README names the cold check (`GUI_COLD_CHECK=1`), the release scoreboard
  (`tools/score.py --release`) and `tools/check.sh`.

## 0.2.0

`v0.2.0` is the first tag that meets the [release standard](release-standard.md) (R1–R8, checked by
`tools/score.py --release`). It follows `v0.1.0`, which tagged the GPU painter on 2026-11-20. This tag holds 124 commits after that one.
The earlier notes are in [release-notes-0.1.md](release-notes-0.1.md).

## What changed since v0.1.0

**Components run once.** A component's setup runs a single time. Values reach the tree through bindings, and structure
changes through `show`, `each` and `dynamic_view`. A signal read while building, laying out, painting or compositing a
node invalidates only that phase of that node. The per-frame re-render path is deleted (K8). Every family (base, form,
data, overlay, menu, content and the rest) has moved to run-once ([ADR-0026](adr/0026-a-component-runs-once.md)).

**Typed layout.** `row`, `column` and `stack` take children through `Lay` slots (`fixed`, `hug`, `fit`, `fill`, `spacer`,
`overlay`). Each container lays out in one pass, with at most two measures and one layout per node. A one-row edit costs
the same at any list length. CSS (`flex()`, grid, block) remains only where an item needs it
([ADR-0027](adr/0027-a-typed-container-lays-out-in-one-pass.md)).

**Typed parts.** A part can only be placed in the slot its parent hands over. Placing it anywhere else is a compile
error (K6).

**Long lists.** The list window mounts only the rows in view. The slice includes a command palette over a million rows.
Scrolling does not remount rows.

**Record and replay.** An app can record a field log with `GUI_FIELD=<dir>`, or through `RunOptions::field`. Time and
randomness go only through `gui::clock` and `gui::random`, so `GUI_REPLAY=<dir>/session.log` replays the session exactly
on the same build, fonts and locale. Replays also become tests, with a progress watchdog and ddmin reduction
([ADR-0040](adr/0040-field-reports-replay-into-tests.md)).

**Verified against a cold rebuild.** With `GUI_COLD_CHECK=1`, each scenario step is compared with a full rebuild.
Seeded generators make random edits in each engine area: structure, presence, dispatch, layout, list window and
reactive.

**Measured counts that cannot rise.** Each `<NAME>-MEASURE` harness counts `setups`, `unmounts` and `bindings` per
interaction, and `tools/score.py` fails if any count goes up. A steady frame runs 0 bindings.

**Engine contracts.** This release adds:

- focus chains resolved in one settle;
- Tab order that follows the invoker;
- layer policies as tracked values;
- popper placement by `NodeRef`;
- presence exits that report their stages, and content that moves between flow and a layer without remounting;
- live text-input modes;
- an announcement queue per window;
- plot hover on the shown frame;
- in debug builds, a fault for a stale snapshot read in a run-once body.

**Styles.** `Design` holds every value that the eight styles need, and components read it live. Switching the theme or
the colour scheme needs no remount.

**Safety.** No crate has unsafe code except `gui-display`, the single OS display boundary
([ADR-0029](adr/0029-one-crate-holds-the-os-display-boundary.md)). Library code denies panics and silent value changes.
Ordinary faults in app code leave the engine correct, and a test covers each of them: a panic part-way, re-entry,
disposal mid-flight and a late answer.

**Public API.** Snapshots in `docs/api/` cover the public API of `gui`, `primitives` and `shadcn`. A change to them
fails the gate unless the snapshot is updated on purpose.

## Numbers

- about 3,170 `#[test]` functions;
- 389 demos scored 99/100 on the Vue reference used for this release. D185 moves subsequent verdicts to shadcn React with Vue fallbacks.
- 85 benchmark pages with recorded baselines (timings are recorded, not gated, per D114).

## Using it

```toml
[dependencies]
gui = { git = "https://github.com/nguyenvanduocit/shadcn-rs", tag = "v0.2.1" }
shadcn = { git = "https://github.com/nguyenvanduocit/shadcn-rs", tag = "v0.2.1" }
```

The toolchain is Rust 1.99.1, pinned by `rust-toolchain.toml`.

## Known issues

The issues still open are outside the release path. Each has an owner and a reproduction in
[issues.tsv](issues.tsv). Known gaps include:

- input text alignment and scrollbars;
- seven bench pages over their steady allocation caps;
- deep list coordinates;
- structural-edit costs;
- replay under load.
