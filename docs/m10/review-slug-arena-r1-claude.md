# SLUG-ARENA r1 review (Claude): PASS

The orchestrator saved this report for the read-only Claude reviewer subagent a5c2b6abd8705471d.

## What was run

- `gpu::slug::tests`: all 6 pass, plain and with `GUI_COLD_CHECK=1`.
- `tools/fixtures/field/test_page.py`: both tests pass.
- #1032 edge labels: probed directly with `python3 -B -c`.

## #1136: arena compaction

- **Frames in flight: safe.**
  - Compaction allocates a new buffer and copies the survivors in a separate submit. It never writes to the old buffer.
  - wgpu keeps the dropped buffer alive while submissions still use it, and the code never calls `destroy()`.
  - Glyph writes still pending are applied before the copy.
  - `compact` runs only from `age`: at `begin`, at overlay start (after `render_scene` submits), and at rest.
- **No stale offsets or bind groups.**
  - `compact` rewrites the cache entries in place and bumps the arena generation.
  - `age_slugs` therefore drops the bind group.
  - Survivors fit in under half the new capacity, so `alloc` cannot grow during compaction.
- **Thrash is bounded.**
  - After a compaction, live data is between 1/4 and 1/2 of capacity.
  - Growth requires fragmenting a free tail at least half the capacity, so copies stay proportional to the encoding work.
- **Steady-frame cost is unchanged.** A steady frame returns early. There is still one rest wake, and at that wake live data is 0, so the arena floors at 256 KiB with no copy.
- **Class 46 holds.**
- **The test catches three broken variants:** a skipped copy, ranges not rewritten, and a missing generation bump.

## NITs

- **N1 (#1136): no test pins the compaction threshold or the free space after compaction.**
  - Two variants pass today:
    - packing to `live.next_power_of_two()`;
    - compacting at half occupancy.
  - Add survivors larger than 64 KiB. Check that the new capacity is the power of two at or above 2× live. Check that releasing one more glyph does not compact again.
- **N2 (#1032): same-label collisions.** This is the same issue as Codex's IMPORTANT finding.
  - `App>Watcher@a` and `App>Other>Watcher@b` both print `Watcher`, and both match `--page Watcher`.
  - Add the site in reports when two pages in a session share a label, and warn when a label filter matches more than one page.
- **N3 (#1032): `page_segment` mis-parses two label shapes.** The old `split(">")[-1]` handled both:
  - an unbalanced `<` in a parent label: `App>a<b@x>Watcher@y`;
  - a parent label ending in `-`: `App>Step->Watcher@y`.

## Failure classes probed

Classes 4, 12, 13, 17, 45 and 46 were probed and are clear.

## Verdict: PASS
