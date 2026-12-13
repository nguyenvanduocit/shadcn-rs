# SLUG-ARENA r1

## Glyph arena (#1136)

The existing expiry sweep invokes compaction only after returning a blob range. At or below 25% occupancy, a grown arena copies the surviving ranges to a fresh buffer in one queue submission. Capacity is twice the live texel count rounded up to a power of two, floored at 256 KiB. Empty reclamation needs no copy submission. Previously submitted frames retain their source buffer, and the renderer drops its old bind group when the generation changes. A frame before the next deadline takes the existing early return. The rest deadline still comes from the last glyph use.

Seed 1136 varies burst glyphs and frame intervals, then moves one or three surviving outlines between two positions. Every frame has damage. Before the fix, the single survivor pinned 1,048,576 bytes after 2.2 seconds of drawing, in both plain and cold runs. With compaction, both workloads returned to 262,144 bytes in one replacement. The survivors rendered the same pixels and retained their encodings. After drawing stopped, one wake released them.

## Field page labels (#1032)

The page filter accepts the full identity, a qualified final segment, or its label. Text reports show the label. Structured rows and profile sample tags retain the full identity. The fixture includes a second page to detect a filter that accidentally selects both. On the old code, `Watcher` selected zero of 17 profile stacks and the FRAME line printed the qualified closure path. The fixed filter selects the same 17 profile samples and 25 samples from four frames as the full name.

## Verification

The six filtered `gpu::slug::tests` and two `test_page.py` fixture tests passed plain and with `GUI_COLD_CHECK=1` on macOS. Both issue repros were red in both modes before their respective fixes.

As a check on the pixel comparison, zeroing the packed buffer before readback failed at the pixel assertion in both modes. The scoped draw-batch score recorded 12 cases, zero REGRESS and zero failed commands at `c22f0463`.

`SHADCN_RS_AGENT=SLUG-ARENA tools/check.sh` passed on the eight merge paths below, including all-target GUI Clippy. Guard records #1032 and #1136 as fixed.

## Merge paths

- `crates/gui/src/gpu/arena.rs`
- `crates/gui/src/gpu/frame.rs`
- `crates/gui/src/gpu/slug.rs`
- `tools/field_profile.py`
- `tools/fixtures/field/test_page.py`
- `docs/research-2026-12-13-slug-arena.md`
- `docs/m10/measures.tsv`
- `docs/m10/slug-arena-handoff.md`

contract-tests: seeded_slug_burst_releases_capacity_while_live_glyphs_keep_drawing, class46_staggered_glyphs_are_released_in_one_idle_wake, class46_slug_survives_fast_frames_and_expires_at_rest, class46_capture_reclaims_the_expired_glyph_arena_without_a_present, QualifiedPage.test_watcher_label_selects_frames_and_samples, QualifiedPage.test_timeline_prints_the_page_label

## r2

The collector now encodes literal `%`, `>` and `@` before joining page labels, and qualifies a site page with the hash of its complete path of site codes. Two bodies can therefore share a label and parent without sharing an identity. The name delta carries the label separately when escaping or qualification would otherwise shorten the leaf. A 240-byte punctuation label round-tripped intact. ADR-0051's existing 256-byte limit applies to the label field itself.

Rank and flame resolve the selection once across their sessions. A shared label selects all matches and issues one stderr warning listing their exact selectors. Session reports add the identity beside each ambiguous label, including when just one of its frames is shown. Structured results and sample tags carry the wire identity. The CLI test checks both the warning and the page identities in rank JSON.

The new Python cases reproduced r1's missing warning, incorrect night-queue selection, and missing `Watcher` after each punctuation-bearing parent. The collector test initially saw the literal `Ops::Queue@night` on the wire. With the new encoding, both literal and qualified versions of the label select only their own samples and print the declared text.

The Slug test drives two expiry sweeps with at least 192 KiB of surviving blobs. Packing without the 2× multiplier yielded 262,144 bytes against 524,288 expected. Compacting at half occupancy changed the generation from 4 to 5 on the next small release. Both broken variants failed plain and cold. The r1 production rule passed both checks.

All 19 scoped tests passed on macOS in both modes: seven Slug tests, six Python page fixtures, four collector unit tests, the intake spill-ceiling test and the end-to-end investigator. The scoped FIELD-ACCEPT measurement reported one case, zero regressions and zero failures. `SHADCN_RS_AGENT=SLUG-ARENA tools/check.sh` passed across all twelve merge paths, including all-target Clippy for gui and gui-telemetry.

The r2 merge paths include all eight paths above and these four additions.

- `crates/gui-telemetry/src/window.rs`
- `crates/gui-telemetry/tests/support/field_referee.py`
- `tools/field.py`
- `tools/fixtures/field/README.md`

contract-tests: slug_sweeps_leave_growth_headroom_above_the_base_capacity, page_identity_preserves_literal_delimiters_and_site_codes, QualifiedPage.test_literal_and_site_labels_containing_at, QualifiedPage.test_duplicate_label_warns_and_identifies_each_frame, QualifiedPage.test_parent_punctuation_does_not_consume_a_child, QualifiedPage.test_label_fits_the_wire_even_when_its_escaped_form_does_not, field_send_b_shutdown_names_have_a_finite_escaped_bound, field_delta_final_name_spills_fit_the_log_ceiling, field_defects_fire_at_their_frames
