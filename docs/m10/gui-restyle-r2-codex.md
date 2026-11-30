# GUI-RESTYLE round 2 Codex verification

**PASS.** All three round-one repros are FIXED, plain and with `GUI_COLD_CHECK=1`.

| Repro | Verdict | Independent observation in both modes |
|---|---|---|
| `exit_supplied` (classes 15 and 3/19) | FIXED | Both the directly declared fade and the parent-supplied fade kept the row mounted on the first exit frame and at 1,999 ms. The unmount callback ran at 2,000 ms. |
| `fixed_exit` (class 15) | FIXED | The named row had `moving.is_some()` on its first exit frame, both with its fixed fade alone and with an additional identity restyle. |
| `static_tracker_cost` (resource cost) | FIXED | A 64-child scene had 4 live render nodes with fixed heights and 4 after adding a constant restyle per child. The toggle harness also passed its assertions of one binding on toggle and zero on the steady frame. |

## D144 conformance

- Commit walks the description through deferred layers for a finite fixed exit or opaque style op. It nominates the row and stores a pending deadline as `until: None`. See `component/presence.rs:40` and `component/control.rs:554`.
- Layout walks the stamped, placed roots and their deferred layers and takes the maximum finite exit from the resolved user styles. The D058 channel now carries durations through `leaving_until`. Presence adds the duration to the original leave time. A nominated row with no resolved exit unmounts in the removal frame. The descendant, layer and same-frame removal scenarios passed. See `layout/write.rs:192` and `component/control.rs:1023`.
- `leaving_copy` stamps ownership and inertness. The pure `leave_style` operation promotes the finite exit on the returned style after resolution and before motion sampling. The memo and `held()` retain the pre-layer result. Cold reuses that result, applies the same layer, and leaves live deadline reporting to live layout. See `component/presence.rs:63`, `layout/patch.rs:927`, `layout/binding.rs:655` and `component/control.rs:1833`.
- The structure generator independently selects plain or component leaves, fixed or bound widths, and width or padding overrides. The exit generator exercises seven row shapes, checking owner lifetime, identity and compositor movement. I ran both generators on the submitted implementation. The implementation report records seed 0 rejecting both temporary mutations, one deciding from fixed motion and one storing the layered memo. Mutation results are from that report.

## Runs

In each mode, `cargo test -p gui --test poc_codex_rs --test restyle --test seeded` passed 3 repros, 13 restyle tests and 11 seeded tests. Separate library filters passed 29 binding tests, 120 component tests and 16 presence tests, with one existing component test ignored. The temporary repro was removed after verification.
