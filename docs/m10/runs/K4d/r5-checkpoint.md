# K4d and K4e joint checkpoint

These are the exact changed source and test paths under the current claims. Include all of these paths from the integrated checkout. The shared files retain their existing K4e hunks and the D058/D059 changes. No index or commit was created to verify a subset of these changes.

## K4d

```text
crates/gui/src/app.rs
crates/gui/src/clock.rs
crates/gui/src/component.rs
crates/gui/src/component/control.rs
crates/gui/src/component/presence.rs
crates/gui/src/component/presence/k4d.rs
crates/gui/src/element.rs
crates/gui/src/engine.rs
crates/gui/src/engine/turn.rs
crates/gui/src/layout/mod.rs
crates/gui/src/layout/patch.rs
crates/gui/src/layout/write.rs
crates/gui/src/list/virtual_list.rs
crates/gui/src/mailbox.rs
crates/gui/src/members.rs
crates/gui/src/port.rs
crates/gui/src/port/tests.rs
crates/gui/src/reactive/effect.rs
crates/gui/src/reactive/mod.rs
crates/gui/src/reactive/runtime.rs
crates/gui/src/reactive/scope.rs
crates/gui/src/reactive/tests.rs
crates/gui/tests/cell_fields.rs
crates/gui/tests/component_lints.rs
crates/gui/tests/dispatch_kinds.rs
crates/gui/tests/k4d_gate.rs
crates/gui/tests/k4d_presence.rs
crates/gui/tests/k4d_r1.rs
crates/gui/tests/k4d_r2.rs
crates/gui/tests/kept_closures.rs
crates/gui/tests/obligations.rs
crates/gui/tests/process_state.rs
docs/adr/0036-user-code-is-entered-through-one-gate-that-asks-its-owner.md
```

## K4e

```text
crates/gui/src/access/bound.rs
crates/gui/src/component/control/tests.rs
crates/gui/src/geometry.rs
crates/gui/src/interact.rs
crates/gui/src/layer.rs
crates/gui/src/layout/attrs.rs
crates/gui/src/layout/binding.rs
crates/gui/src/layout/engine/mod.rs
crates/gui/src/layout/field.rs
crates/gui/src/layout/identity.rs
crates/gui/src/layout/layers.rs
crates/gui/src/layout/place.rs
crates/gui/src/layout/referee.rs
crates/gui/src/layout/referee/tests.rs
crates/gui/src/layout/tests.rs
crates/gui/src/layout/tests/peer.rs
crates/gui/src/motion.rs
crates/gui/src/scroll.rs
crates/gui/src/value.rs
crates/gui/src/value/source.rs
crates/gui/tests/interaction.rs
docs/adr/0026-a-component-runs-once.md
```

## Existing K4g prerequisites in the tested checkout

```text
crates/gui/src/compositor/replay.rs
crates/gui/src/random.rs
crates/gui/src/window.rs
crates/primitives/clippy.toml
crates/shadcn/clippy.toml
docs/adr/0028-a-frame-can-fork-in-release.md
```

The mailbox integration in `app.rs` and `mailbox.rs` uses `WindowHandler::mail_ended` and its wake route. The replay test in `compositor/replay.rs` exercises that route. The state lint names the process seed in `random.rs`, and the component lint checks the added file-I/O bans in both Clippy configs. Keep these changes together with the K4g hunks already present in the K4d claim or land the K4g prerequisite first.

Include the design and research notes cited by the ADRs:

```text
docs/m10/arch-k4d-one-gate.md
docs/m10/arch-k4e-peer-shape.md
docs/m10/arch-k4e-identity.md
```

Include the ADR-0036 index row in `docs/adr/README.md` by hunk. Its adjacent ADR-0037 row belongs to SLICE. Include the K4d and K4e rows from `docs/decisions.tsv` and `docs/issues.tsv` by hunk if the checkpoint includes ledger updates. If those rows are included, carry `docs/m10/arch-k4e-r3-holes.md` and `docs/m10/arch-k4d-r4-mixed-visibility.md` for D046 and D058. Keep the round 5 report, findings and this manifest together under `docs/m10/runs/K4d/`. Test outputs are ignored. Shared planning, SLICE, tooling and script changes were outside the round 5 edit scope.
