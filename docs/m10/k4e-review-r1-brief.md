# [guard:K4e r1] Review brief: K4e, node identity replaces NodePath

Code review of a Rust UI toolkit (nothing security related). Repo: /Users/firegroup/projects/shadcn-rs, branch m10-style, uncommitted working tree. Read:
- AGENTS.md;
- docs/adr/0026-a-component-runs-once.md, the section "As built (K4e; architect decision D025)";
- the K4e row in docs/plan-2026-11-21.md (line ~812);
- the implementer's notes in /tmp/m10/k4e-progress.txt.

## Rules
- Read-only. You may write one repro file, crates/gui/tests/repro_k4e_<you>.rs; delete it afterwards.
- No git writes, no cargo clean, never delete anything under target/.
- CARGO_BUILD_JOBS=4, one cargo command at a time. Wait if the guard reports the limit.
- Every IMPORTANT finding needs its code path (file:line) and a repro you ran. Without a run repro, mark it PLAUSIBLE.
- Tag each finding systemic / architectural / long-term / minor.

## Claims
- **The id.** `NodeId` is 64 bits (geometry.rs:128,146,228): a 2-bit domain (live, cold or synthetic), a 30-bit slot and a 32-bit generation. Each LayoutTree owns one allocator, `Ids`.
  - A freed slot comes back one generation higher.
  - A slot whose generation would overflow is retired.
  - A node keeps its id through patches and keyed moves.
- **Adoption.** The patch still matches by path until K8. `stands_for` (patch.rs:42) and `take_id`/`settle_ids`/`correspondence` (layout/mod.rs:1110-1182) let a node adopt the id it should have:
  - the cold tree adopts the live ids (`layout_carrying`);
  - `forget` keeps its own ids, including the nodes an unwind dropped (write.rs:55);
  - adoption is one-to-one;
  - ids nobody adopted are freed at the end of the pass.
- **Hidden subtrees.** A `display: none` subtree parks its ids with its parent (`Parked` :457, `hide_as` patch.rs:353). It keeps its ids, scroll and a11y id when shown again.
- **A different component instance at the same place** is a new node.
- **Paths are gone from frames.** `FrameNode.path` is deleted; a frame node carries `id` + `seg`. `Frame::path_of` derives the path. NodeKey, AccessKit ids and paint keys come from the id. Motion, interact, focus, access, paint, devtools, overlay, layer, compositor and scroll are all keyed by NodeId.
- **Text runs.** A text run's AccessKit id is a hash folded into the synthetic domain.
- **Issue 25.** An unkeyed sibling's segment is its static place (`Common::place`, element.rs:239), so it keeps its identity when a range beside it grows or shrinks.
- **Focus.** `FocusAt::same` (layout/mod.rs:121) checks whether focus moved without allocating.
- Tests: layout/tests.rs:2226-2475 and component/control/tests.rs:978.
- Bench: allocations, bytes and instructions per frame equal to before on 30 pages.

## Hunt for
- Id reuse: an old id (stale generation) held by focus, motion, scroll, a11y, compositor or a devtools selection after its node is freed. Does anything then act on the new node in that slot? Also check retired slots.
- Live and cold:
  - does the cold tree's adoption hide a real divergence? (The cold path must stay independent enough to catch missed writes.)
  - can cold ids leak into live state or the reverse?
  - check the domain bits.
- Panic recovery: an unwind mid-pass followed by `forget`. Are ids leaked, duplicated or reminted?
- Hidden-then-removed: a parked subtree whose parent is removed. Are the parked ids freed?
- Keyed moves across parents (a node moved to another parent under the same key). Layers. Portals and overlays.
- AccessKit:
  - a text-run hash colliding with a real node, which the domain should prevent;
  - ids stable across frames for screen readers.
- Performance: per-frame allocation added in hot paths (paint, hit testing, a11y) and the size of NodeId-keyed maps.

## Report
Give a verdict, PASS or FAIL, and findings with class, file:line, repro name and output. Write it to /tmp/m10/k4e-<you>-r1.md.

