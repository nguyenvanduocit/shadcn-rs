# SLUG-ARENA r2 verify (Claude): PASS

Reviewer: Claude subagent a5c2b6abd8705471d. The orchestrator saved this report because the reviewer is read-only.

## N1: compaction rule pinned — FIXED

**Test:** `gpu::slug::tests::slug_sweeps_leave_growth_headroom_above_the_base_capacity` (`slug.rs:393`).

What it checks:
- Four large glyphs grow the arena.
- At least 192 KiB survive, and capacity is at least 4× live (`slug.rs:418`).
- The `KEEP_NS` sweep leaves `(2·live).next_power_of_two()` above 256 KiB (`slug.rs:428`).
- Releasing `last` at 1.25·KEEP_NS does not change the generation (`slug.rs:430-435`).

Broken variants, by the test's arithmetic. The reviewer did not rerun them, because that needs a source edit; the handoff reports both failing.
- `live.next_power_of_two()` gives 256 KiB against an expected 512 KiB.
- Compacting at half occupancy would move the generation from 4 to 5.

**Result:** passes plain and with `GUI_COLD_CHECK=1`.

## N2: same-label pages — FIXED

How the fix works:
- **Labels:** `page_atom` escapes `%`, `>` and `@`.
- **Site identity:** a site page gets a hash of its whole site path (`qualified_page`, `crates/gui-telemetry/src/window.rs`).
  - Test: `window::tests::page_identity_preserves_literal_delimiters_and_site_codes`.
- **Selection:** `select_pages` (`field_profile.py:1164`) behaves as follows.
  - A shared label selects all matching pages and prints one warning that lists each `=identity` (`:1176-1178`).
  - An exact identity selects one page.
- **Reports:** `PageIndex.display` (`:1157`) prints `label [=identity]` when the label is shared.

**Tests:**
- `QualifiedPage.test_duplicate_label_warns_and_identifies_each_frame`.
- `test_literal_and_site_labels_containing_at`.
- All six `QualifiedPage` tests pass.

## N3: edge shapes — FIXED

Results of `page_label` (`field_profile.py:1129`):

| Input | `page_label` result |
|---|---|
| `App>a<b@x>Watcher@y` | `Watcher` |
| `App>Step->Watcher@y` | `Watcher` |
| Encoded wire forms of both | `Watcher` |
| `App>Ops::Queue%40night@00ab` | `Ops::Queue@night` |

**Test:** `QualifiedPage.test_parent_punctuation_does_not_consume_a_child`.

## Verdict: PASS
