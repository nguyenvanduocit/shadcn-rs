# Review brief: LIST-GROUP r1 (engine lane, cap 3, round 1 = hunt)

Canonical: D278 in `docs/decisions.tsv`, `docs/m10/design-2026-12-09-list-group.md`, the D278 paragraph in
ADR-0021. Issues 697 (list groups in the accessibility tree) and 756 (AccessKit `position_in_set` is
zero-based). Engineer report: end of `docs/m10/handoff-list-group.md`.

Scope (uncommitted diff): `crates/gui/src/access.rs`, `access/tests.rs`, `devtools.rs`, `element.rs`,
`layout/referee/frame_slot.rs`, `layout/write.rs`, `list/virtual_list.rs`, `list/virtual_list/windowed.rs`,
`windowed/tests.rs`, `crates/primitives/src/listbox.rs`, `primitives/src/select.rs`,
`primitives/tests/select_lists.rs`, `primitives/tests/structure.rs`, `crates/shadcn/src/select.rs`,
`crates/shadcn/tests/slice.rs`, `docs/api/gui.txt`, `docs/api/primitives.txt`, `tools/edgescan/allow.tsv`.
Ignore chatcn and other agents' files.

Check:
1. The design holds: group nodes only in the AccessKit tree; the heading stays built while any member row
   is built (no per-row work in a long list, no remount losing state); set position counts across the whole
   listbox and is zero-based at the AccessKit boundary only (devtools and human ranks stay one-based).
2. Deltas: a one-row shift inside a group sends 3 nodes; boundary crossings 7/8; nothing sent in a steady
   frame. Stale group membership after splice, move between groups, rename, reset, disposal.
3. The referee builds the expected group tree independently of the live path and reads real output; the
   four broken variants in the report would really be caught.
4. Failure classes in `docs/failure-classes.md` the change touches (panic in row/heading closure,
   re-entry, disposal mid-flight, late data) leave the engine correct.
5. Generic-edge rule (AGENTS.md): new generic fns box or forward; the `allow.tsv` change is a ratchet, not
   a loosening.

Rules: read-only except one `repro_<tag>.rs` file per finding, deleted after. Prefix cargo with
`SHADCN_RS_AGENT=REVIEW-LG-<you>`. Run only filtered tests (plain and `GUI_COLD_CHECK=1`); never a full
suite or a whole crate. An IMPORTANT finding needs a code path and a repro that was run; otherwise
PLAUSIBLE or NIT. Verdict: PASS or FAIL with findings (severity, file:line, repro command and result).
