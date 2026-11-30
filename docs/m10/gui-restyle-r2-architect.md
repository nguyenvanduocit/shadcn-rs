# GUI-RESTYLE r2: who decides a leaving row's lifetime (architect, D144, amends D143)

Invariant: a leaving row lives exactly as long as the longest finite exit in its *resolved* styles, anywhere under
its roots, including deferred layers. Owner: layout's exit report (`report_exit_visibility`, layout/write.rs:139),
which already reports to presence per owner (D058, `leaving_hidden`).

## Rule 1, lifetime (option c: the description nominates, layout decides)
- Cost today: `exit_until` (presence.rs:44) and `leaving_copy` (presence.rs:91) each walk the row's whole
  description through its layers, so a leave already costs O(row subtree). Option a costs the same, but commit
  cannot read layout or Motion. Option b's aggregate adds per-resolve work for an O(1) nothing needs. Both rejected.
- Commit: `exit_until` becomes `may_exit(out)`, true if a node declares a finite fixed exit or carries any op (a
  restyle or a bound write, both opaque). Otherwise the row is torn down at once. That is exact: with no ops, the
  resolved style equals the description. A nominated row is held with `until = Pending` and its `since`.
- After the pass, for each nominated owner, layout walks the stamped roots' subtrees and their layers (the
  `leave_frame` shape, mod.rs:1310). It reads each resolved pre-leave exit and reports
  `leaving_until(owner, Option<duration>)`. Presence sets `since + max`. `None` ends the row at the next commit
  in the same frame (D058's extra pass). The description's deadline is gone, so there is one source.
- Never placed: D058 ends it. A layout panic: `recover` clears the index, the stamps renominate, and the next pass
  reports. Revive while Pending works as before. Cold copies the ledger whole (`leaving_hidden` is a no-op cold).
- Peers: Vue reads the leave duration from the mounted element's computed style after the leave class
  (runtime-dom/src/components/Transition.ts:304, 389), not from the vnode, but only on the root element. That is
  the gap we close. Our Motion already folds a removed subtree's resolved exits per root (motion.rs:1375).
## Rule 2, the engine's leaving layer goes over the user result
- `leave_style(&mut Style)` sets `animation = exit.take()` when finite. It is pure and runs at the end of style
  resolve on every node with `held_by`, after the replay, the frozen memo or `HeldWrite::Replay`.
  `leaving_copy` stops writing motion, and its `already_leaving` guard goes.
- The memo and `held()` store the *pre-layer* user style. `leave_style` is not idempotent. A cold build gets the
  same held style and stamp and applies the same function, so it reproduces both.
## Tests (red first, plain and `GUI_COLD_CHECK=1`)
1. A parent-restyle exit keeps the owner alive for the whole fade. The unmount callback runs only at `until`.
2. A fixed exit plus `.restyle(|s| s)`: `moving.is_some()` on the first exit frame.
3. An exit only on a descendant, or only in a deferred layer, with none on the root.
4. A restyle that removes a fixed exit, or ops with no exit: the row is unmounted within the same frame.
5. Broken variant, the memo storing the layered style: test 2 fails cold. 6: a restyle panic on the leave pass,
   and revive while Pending.
- Generator per the brief, plus restyle-removed, descendant and layer exits. Broken variant, presence deciding from
  `common.style.motion`, must fail. Measure: a removed row with bindings and no exit costs at most one extra pass
  per frame, never per row. Consult performance-dx-lead. Revisit with an op-level "may write motion" bit.
## Scope: fits round 2 (presence, control, binding, layout/write; D058 channel). Claim layout/write.rs, mod.rs.
