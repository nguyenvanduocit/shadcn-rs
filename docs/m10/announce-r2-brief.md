# ANNOUNCE round 2: fix brief (engine lane, cap 3)

Round 1 verdicts:
- Claude: PASS (`docs/m10/announce-r1-claude.md`).
- Codex: FAIL (`docs/m10/announce-r1-codex.md`) with 2 IMPORTANT findings.

Read both reviews. Then rebuild each repro as a real test and show it fails before you change the code.

## Fix

1. **A disposed scope still announces** (Codex 1).
   - **Repro:** `scope.run(|| { scope.dispose(); announce("late", Polite) })` publishes `late`.
   - **Cause:** `announcement.rs:166-170` treats "running under a disposed owner" the same as "ownerless".
   - **Fix:** Tell the two cases apart. A call made under a disposed owner publishes nothing; the handle is inert.
   - **Generator:** add a dispose-then-announce step.
2. **A burst reaches the adapter out of order** (Codex 2).
   - **Repro:** 8 polite announcements in one update arrive at the adapter in the order `4,2,6,7,0,1,5,3`.
   - **Cause:** `accesskit_consumer 0.39.2` collects additions in a hash set (`tree.rs:80,225,641`), and the macOS adapter speaks them in callback order.
   - **Fix:** Preserve call order through that boundary, for example by publishing at most one new child per politeness region per update and queuing the rest for the next updates. Each further update is driven by the existing access wake, not by a frame.
   - **Research:** Note in the research note what React Aria and Flutter do, and why your choice keeps the latency of a burst low.
   - **Generator:** add several same-priority calls per update. The referee reads the adapter callback order, not only the tree.
3. **Process-wide state** (SNAPSHOT-READ sweep, class 17). The `process_state` audit flags `WINDOWS` in `announcement.rs`.
   - Make that state per pipeline or per world, the same as the queue, with no process-global map. If a weak index is truly needed, route it through the existing per-world registry.
   - Then the audit passes.
4. **Trybuild drift.** The `IntoElement` implementor list in the trybuild expected outputs changed. If ANNOUNCE caused it, fix it; otherwise say so.
5. **A late relabel speaks twice** (Claude N1). Pick one:
   - ignore a `label` call made after the child is published, with a debug fault naming it;
   - or document that `label` must be set before the turn ends, and assert that.
6. **The report** (Claude P1). Fill in the round report with:
   - the red-first runs;
   - the broken-variant run, for example region children reversed at seed 0 step 2;
   - the seed counts.
7. **The generator** (Claude P2). Extend the existing access generator, or link yours to it. Add steps for owner disposal, `label`, two windows, and view-tree edits interleaved with speech.

## Snapshots (53)

The Log regions are intended, so update the expected accessibility snapshots and assertions. Do not hide the regions.

The files are in `crates/primitives/tests` (snapshots), which K8 holds until it commits its sweep fixes. Do everything else first. When I hand you `crates/primitives/tests`, update the 53 snapshots (SNAPSHOT-READ listed them in its report), plus any in shadcn and gui.

## Run

Run each of these plain and cold:
- `cargo test -p gui --lib access`;
- the announcement tests;
- `process_state`;
- trybuild.

Then run `tools/check.sh` once the tree is settled.

Add a "Round 2" section to `docs/m10/announce-r1-report.md`. Don't commit.
