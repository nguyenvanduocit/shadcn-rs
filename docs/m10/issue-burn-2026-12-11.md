# Issue burn queue, 2026-12-11

Status: the user's mandate (2026-12-11): keep working until every issue is done, one writer at a time (D340).
Queue made by the engineering-manager triage on 2026-12-11. The orchestrator runs it top to bottom; decisions in
section 2 go to the owning role agent. Chatcn (section 4) runs last and only after asking the user (paused 2026-12-09).

Progress (updated as tasks land):
- HIT-TABLE-INCREMENTAL: merged 3a476797.
- HEAD-SCROLL-FAILS: merged fa009ed5 (959, 964, 269 fixed). Build volume swept 98% → 72% (938 fixed).
- BUILD-BENCH: merged 219493c2 (967). Baseline: cold 62 s / 118 s with 2 builds, incr 13.5 s / 33 s, no swap.
- BUILD-SHARE-DISK: merged 97af0458 (968, 970, 982).
- EM D373: B1 BUILD-GATE parked, 966/971 closed (reopen on swap > 0 or cold+2 > 150 s). D374: 969 → CHECK-SLIM
  (b waits on architect D377). D375: contract-tests rule in the guard + review skill (977 closed). D376: 975, 979 → TREE-GREEN-2.
- CHECK-SLIM: merged 6c6820cb (969), with the GPU peer research (docs/research-2026-12-11-gpu-render-peers.md;
  issues 992–996 filed from it; GPU-PEER-BENCH task added).
- TREE-GREEN-2: merged 85825175 (845, 941, 975, 979, 990, 636; 961 → 986 budget call; 827 → performance-dx-lead).
- TREE-GREEN-3: merged c6cd4534 (1000, 997, 987, 986, 998, 684; 988 rest → 1003).
- GPU-QUICK: merged dfb8bf7d (992, 994, 995; failure class 46; 1005, 1006, 1009 filed).
- APPEND-ALLOC: merged ef651096 (1001, 1003; D383 → D384 ceilings; leftovers 1007, 1008).
- FIELD-OBS-OPS: merged 7df926bc (1002; D385 baseline move named D317 + FIELD-DETECT; D386 lock in a due wake;
  wobble is 852; 1010 filed).
- L2-COUNTS split into L2-COUNTS-A (91, 92; D372), -B (95, 96, 99), -C (97, 98, 100).
- L2-COUNTS-A: merged 005869f7 (91, 92; D387 baseline).
- NOVA-CODE-WRAP: merged 81d6f3e0 (314; 1011, 1012 and a tab-break issue filed).
- L2-COUNTS-B: merged 00b6144d (95, 96, 99).
- FIELD-DELTA-MEASURE (925, 927, 928; D388, D389): r1 Codex FAIL / Claude FAIL (F1–F4); r2 fixes done, r2 verify
  running (Codex 0c439b15, Claude a1b676f0f542142d1).
- PLOT-MARK-RADIUS: merged caf29b19 (362; D390; #1024 filed).
- FIELD-DELTA-MEASURE: merged 7a80ddd4 (925, 927, 928; D388, D389; r3 PASS; 1018 filed).
- SHAPE6-FLOORS: merged 1f2d7e3b (467; D391 keeps 7 RTL floors against #1025; #1026 filed).
- L2-COUNTS-C: merged b8f1ce6d (97 closed, 98, 100; filed 1027, 1031, 1033, 1034).
- FIELD-QUALIFIED-NAMES: merged 6c8a708a (118, 1030; D392 → D393 → D394 → D395 final: static code identity, no
  mount order; failure class 47; filed 1028, 1029, 1035, 1036). Guard: inline-script writes now blocked (1038).
- BASELINE-STALE (#1033, systemic): r1 Claude PASS / Codex FAIL (cost: resize miss, unread baseline propagates);
  r2 PASS both (shared answers_final, per-child baseline-read set; 1037 fixed, 1039 filed). Merged 7c36def9.
- LIST-HEAP-GROWTH: merged 44108bcb (34; scroll histories capped at 64 steps; the heap referee is byte-exact;
  1076 ExtentTree budget → performance-dx-lead, 1077 field replay Shown map filed; r3 PASS).
- L2F (78, 101, 1027, 1031, 1034, 1040): architect D396-D400. D397 drops D095's fixed width counts for
  no-repeat rules plus a tripwire at 8. D398 accepts 1031 with a bounded exception. D399 brings the deterministic
  gates back. D400 sends 1034 and 1040 to an engineer. D396 moves item fields into container slots: CSS
  `flex()`/`css_grid()` builders and a ratchet at 0; deleting the Style fields waits on #1062 (chatcn: migrate or
  remove, owner PM + user). #1063 is display/flex_direction/flex_wrap. Split, run in this order: L2F-GATES (101,
  1027, 1031) → L2F-FIX (1034, 1040) → L2F-ITEMS-ENGINE (78a) → L2F-ITEMS-GUI-PRIM → -SHADCN-A → -SHADCN-B →
  -DOCS (port) → L2F-ITEMS-CHATCN (port, by batch; D401, the owner: "migrate hết") → L2F-ITEMS-DROP.
- TELEMETRY-DATA-LOSS: merged 542d0033 (901, 900, 902, 903, 1078; class 48; 1079-1083 filed; r3 PASS).
- Owner D401 (2026-12-12, "migrate hết"): chatcn's Style item fields are migrated too (#1062).
- L2F-GATES (101, 1027, 1031; D397-D399): r1 done. The strict gates are red on HEAD's engine: #1084 (D398's 2 is
  exceeded: an exempt item's subtree, nested baseline rows 2^k, a repeat at a 50% child) and #1085 (the scaling gate:
  a ratio column chain grows with depth, x2.19). Architect: D402 supersedes D398 (a size-plus-baseline measure, task
  L2F-BASELINE); D403 sets a tail scaling rule (24 vs 12, x1.05), and the ratio chain is a real finding (task
  L2F-RATIO-DEPTH). L2F-GATES merged bd217e5d (101, 1027 fixed; 1031 superseded by D402; review r1 Codex FAIL /
  Claude PASS, r2 PASS; 1086 to the architect, 1087 and a wording NIT to L2F-BASELINE). Uncommitted:
  docs/m10/review-l2f-gates-r2-claude.md, which goes in with the next L2F commit.
- SCROLL-OVERFLOW-RANGE (148): engineer r1 running, now a Codex engineer (cb3101d5) after the Claude engineer hit its
  5-hour limit. Scope now includes end padding on in-flow bounds only, and one RTL overflow frame. r1 fix done:
  Chrome goldens pass, ScrollAreaDemo scores 100. r1 review running (Codex 219dbedd, Claude).
- SCROLL-OVERFLOW-RANGE r1 review: both FAIL. Claude F1: a Hidden axis takes wheel scroll (permission read from a
  magnitude). Blink in-flow geometry (pre-inset offset, margin strut, grid tracks), column-reverse start side, and a
  referee that repeats the engine's rule (class 35). r2 running (same Codex engineer).
- STEADY-LIST-HOOK (922, 923): r1 done. 923 fixed (0 re-hover). 922 partly fixed: list measure 0, but the owner
  callback still runs; the remainder went to the architect as a new issue. Steady message-scroller 335,720 → 270,342
  instructions. r1 review running (Codex 7e73811e, Claude). L2F-FIX waits until SCROLL-OVERFLOW-RANGE merges,
  because they share block.rs, grid.rs, chrome_layout.rs and typed_layout.rs.
- 2026-12-12 root-cause research on the three looping areas (the user: "dùng mental model, và các references để tìm
  giải pháp triệt để"):
  - **Scroll range:** docs/research-2026-12-12-scroll-range-root.md, D405–D409. In-flow bounds come from the placing
    algorithm through one function; the origin is the algorithm's output; extent and permission are separate
    (`user_range`/`program_range`); the referee is Chrome-first with a meta-test. All of it lands in
    SCROLL-OVERFLOW-RANGE r2 (split rule: SCROLL-USER-AXES). Filed 1091–1094. The compositor half waits for
    STEADY-LIST-HOOK to release compositor/{mod,tests}.rs and interact.rs.
  - **Steady list:** docs/research-2026-12-12-steady-list-root.md, ADR-0054 (proposed), D411–D415. The on_layout hooks
    go; lists publish tracked outputs; `Stick` is engine-owned; a request retires only into its placement's anchor;
    a dirty handle worklist. #33 closed (superseded). Filed 1095, 1096. Tasks: STEADY-LIST-HOOK r2 (anchor fix) →
    LIST-OUTPUTS (6.3-astra) → LIST-OUTPUTS-PORT → ON-LAYOUT-REMOVE (chatcn edits allowed, D410) → HANDLE-WORKLIST
    (6.3-astra).
  - **Layout bridge counts:** docs/research-2026-12-12-layout-bridge-root.md, ADR-0055 IMA (proposed), D416–D421.
    Intrinsic pair, measures carry baselines, one layout per child per parent run, keys by projection, a derived
    measure model replaces calibrated constants. L2F-RATIO-DEPTH parked (D419; #1085 → IMA-KEYS). Filed 1097, 1098.
- STEADY-LIST-HOOK: merged 83c31cc1 (923 fixed; 922 → LIST-OUTPUTS; r2 anchor fix under D413, Codex r2 PASS).
- DOCS-ROOT-RESEARCH: merged 30dffad2 (ADR-0054, ADR-0055, three root notes, D405–D422, loop-breaking procedure).
- SCROLL-OVERFLOW-RANGE: merged e3f8bfea (148, 1099). r2 Codex found class 35 again (leaf overflow from gui), so it went to
  the architect: D423, the referee measures leaves from the test's own data. That exposed #1099 (leaf overflow before the
  clamp); EM D424 granted r4; r4 PASS on both reviews.
- LIST-OUTPUTS: merged 69f2ffd6 (35, 879, 1100; class 57; r1 Codex FAIL on held end space, r2 PASS both). 922 →
  HANDLE-WORKLIST.
- LIST-OUTPUTS-PORT: stopped on engine gap #1107 (ListView lacks end space). D427 adds `end_space`. Task
  LIST-OUTPUTS-END (engine) runs first, then the port resumes.
- L2F-FIX r1: FAIL. Claude F1: the content minimum is applied under `min-height: 0` (an r1 regression). Codex: the
  ratio percentage basis is lost in definite-height rows. Loop check (D422): ratio rules are spread over 46 sites in 5
  files. D426 creates RATIO (one `ratio.rs`, a Chrome golden matrix, class 58), which takes 1102, 1103, 1104 and 1108.
  L2F-FIX r2 shrinks to 1034, 1040 and F1.
- L2F-FIX: merged 09ba0124 (1034, 1040; D425 the flex column follows Chrome's 60; r2 PASS both).
- LIST-OUTPUTS-END: merged d17b382f (1107, 1109; D427; class 59 "read-after-write moved to a published snapshot").
- IMA-TRACE: merged 6a899f9c (1086, 1087). R3 had repeated class 35 in r1 (grouping by the engine's key), fixed in r2
  with the referee's own question identity. The 1085 diagnosis: M1 + M3 only, so ADR-0055 stands and IMA-KEYS owns it.
- LIST-OUTPUTS-PORT: r1 Codex FAIL (4 IMPORTANT: class 59 batched append, the auto_scroll-off hand-off, re-arm within
  the edge threshold, frozen thumb class 35); r2 fixed all four port-side, Codex verify PASS. Merge queued.
  Next: ON-LAYOUT-REMOVE (brief `docs/m10/on-layout-remove-brief.md`). Merged 290cfed4.
- ON-LAYOUT-REMOVE r1 stopped on engine gaps #1113 (ScrollHandle publishes before the feedback step) and #1114 (no
  tracked wheel at an edge). Second port in a row to find a missing output (after #1107), so D422: architect closed the
  class with ADR-0054 §2.6 (D428: the full hook surface mapped to outputs/requests, checked against all 23 callers;
  D429: tracked `wheels()` incl. edge-clamped steps, `reveal_child`). New engine task SCROLL-OUTPUTS owns 1113, 1114.
- L2F-BASELINE started (6.3-astra xhigh) while SCROLL-OUTPUTS waited for the architect. Mid-task architect ruling D430
  (B answers keyed on what the whole answer reads; `baseline_reads_height`). r1: Codex FAIL (4 IMPORTANT), Claude FAIL
  (1 IMPORTANT); two of them hit the new deferral (`defer_to_parent`) from both sides. r2 brief
  `docs/m10/l2f-baseline-r2-brief.md`, which waits until SCROLL-OUTPUTS goes to review (one writer, D340).
- SCROLL-OUTPUTS r1 started (engineer c9823e37); the two chatcn `take_wheeled` reads are moved in this task (D410).
  r1: Codex FAIL (6 IMPORTANT), Claude FAIL (1). Both causes came from D428 itself, so the architect ruled before r2:
  D431 (getters are tracked; commands run untracked through one entry on the live model; class 60; a feedback write
  costs a pass only if it marks work, so #1101 is re-homed here) and D432 (the last permitted pass publishes nothing;
  one request slot with a generation; reset keeps offset, request and generation). r2 brief
  `docs/m10/scroll-outputs-r2-brief.md`; waits for L2F-BASELINE r2 (one writer).
- L2F-BASELINE merged e727091c (1084, 1087, 1088, 1116). r2 grouped the five r1 findings by mechanism: one
  child-work collection for local and deferred layout; content width in either question order; a declared leaf
  baseline-reads-height; projected-cell counting. r2 PASS from both reviewers.
- SCROLL-OUTPUTS merged 53184a1c (1101, 1113, 1114). r2 PASS from both reviewers under D431/D432.
- RATIO r1 started (6.3-astra xhigh, D426). ON-LAYOUT-REMOVE r2 is next, after RATIO goes to review.
- RATIO r1: Codex FAIL (5 IMPORTANT), Claude FAIL (2), all Chrome 145 mismatches. They showed gaps in the D426
  contract itself, so the architect refined it before r2: D433 (L1-L7, Blink's rules: two kinds of limits, inline size
  from content, percentages inside ratio.rs, basis before content) and D434 (enforcement by an opaque `Ratio` type, not
  regex; the Taffy root and absolute adapters; general-grid rows go to GRID-RATIO #1121). r2 brief
  `docs/m10/ratio-r2-brief.md`; waits for ON-LAYOUT-REMOVE r2 (one writer).
- ON-LAYOUT-REMOVE r2 (port, last round) started on top of SCROLL-OUTPUTS.
- ON-LAYOUT-REMOVE merged 9328b80c: both hooks gone. r2 Codex FAIL on the follow tolerance, which is the same class as
  LIST-OUTPUTS-PORT r1 #3 (each component invents a threshold over an exact-end hold). Loop check, so the architect
  ruled D435: the engine owns `Stick::End { within }`. New task FOLLOW-WITHIN (#1122); the merge went first per the
  architect.
- RATIO merged 8c4f5495 (1102, 1103, 1104, 1108, 1119, 1120). Enforcement is by an opaque `Ratio` type. The Chrome
  covering array has 2,789 rows. r2 PASS from both reviewers.
- FOLLOW-WITHIN merged a3f9ba7b (1122). r1 failed both reviews. The architect ruled D436: enabling follow only arms
  it, setters are judged against the last settled position, and there is one end tolerance per scroller (class 61).
  r2 passed both reviews.
- IMA-INTRINSIC r1 (6.3-astra xhigh; 1111, 1112, 1125): layout_bench 170,007 → 145,006 misses. Both reviews
  failed: 9 Chrome-145 cases from Codex, plus class-58 flex cases and five red Taffy-oracle generators from Claude.
  The architect ruled D437: intrinsic sizing shares item construction (flex) and track sizing (grid) with layout,
  and the phase is a type. The cold referee lays out under MinContent/MaxContent and never calls intrinsic.rs. The
  pair store is bounded at 16 per node. r2 is paused while HANDLE-WORKLIST r2 writes.
- HANDLE-WORKLIST r1 (#922): steady instructions 188,045 → 151,062, with 0 owner runs at rest at 1k and 100k rows.
  Codex FAIL with 3 IMPORTANT findings:
  - a feedback mark does not make the frame busy;
  - eligibility is tied to Mounted;
  - a thumb press releases Row without marking.

  Claude PASS with 3 NITs.
- HANDLE-WORKLIST merged 8d460a05 (922). r2 passed both reviews.
  - Eligibility follows the subscription index.
  - A feedback mark makes the frame busy.
  - Every stick change marks its handle.
  - The four at-rest keys are EXACT in score.py.
- IMA-INTRINSIC r2: all 9 Codex r1 findings and both Claude r1 findings fixed. Claude PASS, Codex FAIL on one D437
  point: the row.rs single-line path still constructs items itself. The architect ruled D438: shared basis, minimum
  and hypothetical-size functions, and row.rs is not an exception. r3 (last under the cap) is in progress.
  Class 35 oracle risk filed to IMA-GATES.
- #1089 resolved, by the on_layout removal plus HANDLE-WORKLIST (0 owner runs at rest).
- GUI-HYGIENE merged 54b7767f (1130, 1029, 1035). Release gui builds with no warnings. The devtools token is
  listed in the order audit. field_log is equal with field on and off, plain and cold. Codex PASS.
- IMA-INTRINSIC merged b622107f (1111, 1112, 1125). r3 PASS from both reviewers. #1131 (oracle vs Chrome sample) went to
  IMA-GATES, #1132 to IMA-KEYS.
- TELEMETRY-FIX r1: #1079 fixed. The independent Codex review FAILED with 3 IMPORTANT findings:
  - an in-flight group is counted as lost;
  - the test still depends on wall time;
  - the replay assertion accepts the wrong group.

  r2, the last round, is following docs/m10/telemetry-fix-r2-brief.md.
- IMA-KEYS r1 (D439): the named report went from 28 to 8 over-bound nodes, with 0 repeats, 0 unequal merges, R5
  growth 0 and 145,005 misses. The full sweep still shows 9,132 over-bound occurrences in 59 seeds (#1127, #1133). This
  is a loop signal (D422), so a fresh architect is researching the measure-bound invariant itself, with peers Blink,
  Taffy, Yoga, Flutter and Compose.
- D440 (fresh architect, loop break): ADR-0055 s5's per-node source model is withdrawn and replaced by the edge law.
  A child's distinct widths and questions may exceed its parent's only by a per-algorithm table. New task IMA-EDGE
  takes 1127 and 1133. IMA-KEYS r1 is in review (Codex 6.3 and Claude) against D439 as amended by D440.
- TELEMETRY-FIX merged 703d86da (1079, 1082, 1083, 1036). r2 Codex PASS.
- IMA-KEYS merged e1d9451f (1085, 1110, 1126, 1132). r1 failed both reviews: the declared reads were derived from
  style. The architect ruled D441: reads are recorded by construction through an In<'_> wrapper, and each entry is
  keyed on a mask of what it read. r2 passed both reviews. Over-bound counts (15,448, informational) are now IMA-EDGE's.
- LIST-ALLOC-SLUG r1 (1117 list part, 1075): Codex FAIL (an empty splice wakes height readers), Claude PASS.
  #1135 (the real-frame path copy) is pulled in, and #1134 (the Select remainder) went to PERF-DX. r2 is in progress.
- LIST-ALLOC-SLUG merged c22f0463 (1117 list part, 1135, 1075). Both r2 reviews PASS.
  - A held publication never forces a sum-tree copy, and equal publications let readers sleep.
  - Slug glyphs age on gui::clock and are released in one idle wake.
- IMA-EDGE K0 falsified D440. Chrome-legal flex needs 3 child widths from 1 parent width, and the sweep found 4,012
  fresh / 5,944 live violations. The architect ruled D442, superseding D440 and D421: no per-node or per-edge question
  count is gated.
  - Built-in layouts keep the by-construction properties and are gated by R5 slopes on 64-deep random chains.
  - User layouts get Compose's one-measure rule. performance-dx-lead is consulted on the Solver API before K2.
  - 1127 and 1133 close as legal CSS once the deep-chain R5 passes.

  This closes the count-bound loop (D084–D397, ADR-0055 s5, D440) by design.
- IMA-EDGE K1 found positive R5 slopes (#1137). The architect ruled D444: row over column-wrap is a regime artifact,
  flat within each regime. R5 now compares repeated blocks inside one deep tree under a fixed regime. #1139 holds
  seed 0's Chrome divergence.
- SLUG-ARENA merged 8696f37d (1136, 1032). Both r2 reviews PASS.
  - The glyph arena compacts while glyphs are still drawn.
  - Page labels are escaped at the collector, and shared labels warn.
- IMA-EDGE resumed on D444 as the only writer.
- D445: a Measure question carries a wants-baselines bit, and the block rule widens to 6 repetitions with blocks
  2–4 gated. This fixed #1140 and #1141. Next, #1142 (1,032 → 1,416 → 1,800) and #1143 (402 → 408) surfaced.
- D446: forwarding a limit is not reading it, and grid asks baselines only from baseline contributors. The block
  rule is now 8 repetitions, blocks 2–6 gated, and it fails on two or more rising steps.
  - Standing rule for the engineer: sweep to completion, cluster the failures, diagnose each cluster with four
    questions, and fix within the contract.
  - Escalate in one batch, and only for a contract change or a cluster where two fixes failed.
- REPLAY-HEAP r2: both reviews PASS (r1 Codex FAIL: replay dispatched into a frame live had evicted).
  - Live and replay now share one eviction rule.
  - Heap growth is 8 B (was 666,520 B).
  - A resize fallback keeps the original frame and scroll position.
  - Merged dd146806 (gate PASS), and the task is done. IMA-EDGE resumed as the only writer.
- IMA-EDGE after D446:
  - Fixed: #1142, #1143, #1139, grid baseline contributors, K2 admission, and K3 (model removed).
  - Gates passed: 674 seeds, Chrome and Taffy, and the D443 perf gate (140,005 misses, ×1.0016 instructions).
  - Blocked on #1145, 7 of 1,860 R5 cases: deep 1fr/2fr chains grow f32 widths to 9.6e31, where Chrome saturates
    at 24.8M, and two arithmetic paths then differ by one float step.
  - The block rule was rewritten three times in one day, a loop sign (D422). A fresh architect researcher is ruling
    on the numeric domain by design. Filed: #1144 (RATIO) and #1146 (IMA-INTRINSIC).
- SELECT-OPEN-ALLOC started (#1134) with engineer 10d8da06 while IMA-EDGE waits. It will be paused when the ruling
  lands.
- SELECT-OPEN-ALLOC r1 handed off. Release first-open allocations went 2,344 → 1,879 at 1k and 2,342 → 1,877 at 10k,
  with nine bindings throughout.
  - Text properties fell 174 → 0, blank displays 246 → 128, and glyph drawing 167 → 1.
  - The Codex and Claude r1 reviews are running.
- D447 (fresh architect): every layout length that crosses a node boundary is finite and capped at ±2^25 px, as in
  Blink, Ladybird and Servo. The R5 gate is unchanged; this breaks the loop of gate rewrites.
  - #1145 was superseded by #1147 (IMA-EDGE).
  - IMA-EDGE resumed as the only writer.
  - performance-dx-lead was asked for the cap's instruction budget.
- D448 (performance-dx-lead) sets the cap budget:
  - At most ×1.003 instructions per edit and ×1.005 in total.
  - Misses stay at exactly 140,005, with 0 fields clamped in the bench.
  - No new allocations, and the key, entry and answer types keep their sizes.
  - The counter stays in release, behind one range-and-NaN test per field.
- SELECT-OPEN-ALLOC r1: Codex FAIL with 2 IMPORTANT findings, Claude PASS with 1 NIT.
  - A panic in `Picture::draw` leaves the new input paired with the old display. The order bug predates this task.
  - The `family_names` scratch keeps its peak capacity (1.57 MB).
  - The r2 brief is ready. It starts when IMA-EDGE hands off its r1 (one writer).
- IMA-EDGE after D447 stopped at #1148. The cap removed every out-of-domain value, but 15 failures remain in the
  domain (there were 7 before).
  - The cap costs ×1.030 instructions against a budget of ×1.003.
  - 4 Chrome boxes are a real bug: seed 1000045 has a root height of 5.59M where Chrome gives 1,249.
  - D447's prediction was falsified, and this is the fifth rule step in one day. Loop rule: a committee of two model
    families (Codex 6.3 astra xhigh and Claude Opus 5.5 high) is diagnosing the gate against the engine. Brief:
    docs/m10/committee-r5-loop-brief.md.
- SELECT-OPEN-ALLOC r2 is running as the only writer while IMA-EDGE waits.
- Committee consensus after two exchanges:
  - **Diagnosis.** The fault is mainly in the referee, and the cap made it worse. The in-tree rise count assumes that
    blocks repeat their inputs, but 1fr/2fr, ratio and percent chains scale by 3 to 9 per level. All 15 failing
    chains saturate, and none that stays below E rises twice.
  - **IMA-EDGE-A goes to review now**, with the D447 clamp removed. The R5 gate has three parts:
    - the four mutations on stationary chains;
    - D446 only on in-domain chains (finite, below E);
    - out-of-domain chains reported, and gated only on the properties that hold by construction.
  - **New tasks:**
    - IMA-EXTENT: finite arithmetic at the producer, following Blink. It also covers the D448 budget, class 63 and
      the seed 1000045 Chrome boxes.
    - IMA-COVER: pair coverage and a fifth mutation.
    - IMA-GROWTH: research on a symbolic closure proof, later.
  - The D447 architect was asked to record the superseding decision.
- D449 was recorded. It supersedes D447's implementation and D446's growth criterion, and adds condition (d): the
  out-of-domain set is pinned as an exact list, and any chain that changes class fails.
  - Tasks IMA-EXTENT, IMA-COVER and IMA-GROWTH were added, with their issues.
  - #1147 was re-homed to IMA-EXTENT.
- SELECT-OPEN-ALLOC r2 fixed the picture-panic retry and the family-stack reclaim (back to the 591,030 B baseline),
  and the generator now sees stale scratch. The budget is unchanged at 1879/1877.
  - Kept reviewers are verifying.
  - IMA-EDGE resumed on D449 as the only writer: clamp removed, domain-scoped R5 gate, and #1152 (API snapshot).
- SELECT-OPEN-ALLOC merged 1014786f (#1134): both r2 reviews passed and the task is done. Build dirs of 10 done tasks
  were removed.
- #1076 decided:
  - D450 (performance-dx-lead): at most 8,192 measured runs per list, evicted back to 6,144 starting from the run
    farthest from the anchor. Tree ≤ 512 KiB.
  - D451 (architect co-sign): protects the request target and the Stick::Row row. Eviction runs in the measure step,
    never on the last pass, and the model computes the eviction set itself.
  - Task LIST-EXTENT-CAP is added and claimed. It starts when IMA-EDGE goes to review.
- IMA-EDGE-A on D449 is functionally green:
  - 1,708 in-domain growth cases pass, and all 228 out-of-domain cases are pinned and structurally verified.
  - The four mutations are caught.
  - Checks passing: 674 seeds, Chrome, 6,688 Taffy fixtures, keys, and check.sh. #1152 is cleared.
  - Instructions are ×1.048 against its own pre-EDGE binary, which breaks the D443 limit of ×1.002.
  - #1153 is re-homed back to IMA-EDGE, and the engineer profiles and fixes it before review.
- #1153 fixed: idle trace scopes went from 140,006 entries to 1, and instructions are ×0.996 against pre-EDGE.
  - IMA-EDGE r1 review was launched with the IMA-KEYS reviewers (Codex 73a9b266, Claude aa596a70).
  - LIST-EXTENT-CAP was started with engineer 10d8da06 as the only writer.
- LIST-EXTENT-CAP stopped on #1154. Prefetch is a pixel margin, so zero-height rows let it cover any number of rows:
  65,538 keys for N = 65,536, while the protected window grows with the row count.
  - D452 (architect): the window is bounded in rows. Visible rows ≤ ceil(viewport px) + 1, and prefetch is
    min(margin, 256 rows). Rows past the budget are not built but stay reachable by index.
  - Task LIST-WINDOW-ROWS started first, with the same engineer. LIST-EXTENT-CAP is parked until it merges.
  - performance-dx-lead was asked for the row budget.
- IMA-EDGE r1, Claude: FAIL with 1 IMPORTANT finding (class 62). A row-wrap stretch turns a forwarded height into the
  child's known height without recording LIMIT, so available heights 40 and 80 merge.
  - The Codex reviewer hit a provider content-filter false positive and was resumed with a reworded prompt.
- IMA-EDGE r1, Codex: FAIL with 3 IMPORTANT findings.
  - Stretch, content basis and the keyword probe lose a forwarded read (class 62, the same as Claude F1).
  - Grid auto-repeat counts the area-template rows as fixed.
  - The class repeated from IMA-KEYS, so it went to the D441 architect.
    - D454: a forwarded limit is an opaque `Fwd` token, so the compiler rejects any use that does not record it.
    - Propagation now happens in one place, from the reads of the answer actually used.
  - The r2 brief is docs/m10/ima-edge-r2-brief.md. It starts when LIST-WINDOW-ROWS hands off.
- D453 (performance-dx-lead): the row budget keeps both values, V = ceil(px) + 1 and P = 256. Release counts must be
  equal on every list workload.
- LIST-WINDOW-ROWS r1 handed off (#1154).
  - Zero-height probe: 66, 257 and 257 keys (was 66, 8,194 and 65,538). The straddling run builds 401 keys (was
    2,050).
  - 83 scoreboard cases, 0 REGRESS, and steady list work stays 0.
  - Filed #1155 (counters for the Select fixture) and #1156 (+1.8–2.85% instructions, but the flat control also rose
    2.42%).
  - Codex and Claude r1 reviews launched with the list reviewers.
- IMA-EDGE r2 started on D454 (the `Fwd` token) plus the grid auto-repeat fix, as the only writer.
- LIST-WINDOW-ROWS r1 failed both reviews.
  - Architectural cause: one contiguous block ending at the anchor. A zero-height run longer than V uses up the
    budget, so visible rows go unbuilt, which gives a wrong landing, a frozen wheel, a blank viewport and a cold
    mismatch.
  - Codex also found: zero prefetch still mounts 257 rows; a scale change keeps the stale cap; the fault fires on
    ordinary lists.
- D455 (architect) supersedes D452.
  - Rows are chosen from geometry: every row ≥ 1 device px in view, then sub-pixel rows up to V.
  - The window is the pixel span plus a gap list, and the scroll clamps to the extent.
  - The referee is an independent model plus a pixel check.
  - New failure class 64, because 63 is reserved for IMA-EXTENT.
  - The r2 brief is ready and starts when IMA-EDGE hands off its r2.
- The Codex account hit its usage limit; it resets 2026-12-19 11:07. Reloading the engineer did not help.
  - IMA-EDGE r2 moved to a Claude Opus engineer (paseo aad3cfae), which continues from the tree and the handoff.
  - D456 (engineering-manager): until the reset, the Codex review slot is filled by a second, independent Claude
    reviewer, and Claude engineers stand in for Codex engineers.
- IMA-EDGE r2 handed off by the Claude engineer.
  - `Fwd` token (D454) and the grid auto-repeat fix.
  - Gates: R5 at 854 in-domain chains per width, 674 seeds, Taffy, Chrome, oracles and keys all pass.
  - Instructions ×0.9989.
  - Filed #1157 (flex_wrap seed 92, `stretches()` with an unresolvable percentage width). It predates this task and
    is outside its gate.
  - Verify round: the kept Claude reviewer, plus a fresh Claude reviewer in the Codex slot (D456).
- IMA-EDGE merged as ad35e6ef (gate PASS, task done). Both r2 reviews passed.
  - Closes 1127, 1133, 1137, 1139, 1142, 1143, 1145, 1148, 1152 and 1153.
  - This ends the day-long count-bound loop:
    - the `Fwd` token makes a missed read impossible by construction;
    - the R5 gate runs only in-domain, with out-of-domain chains pinned;
    - layout_bench drops to 140,005 misses, with instructions at ×0.9989.
  - Next in that area: IMA-EXTENT (finiteness at the producer), IMA-COVER, IMA-GATES and GRID-RATIO.
- LIST-WINDOW-ROWS r2 resumed on D455 with a Claude engineer as the only writer.
- LIST-WINDOW-ROWS r2 handed off:
  - Rows are now chosen from geometry, and gaps are kept as spacers at their real height.
  - 19 new tests and 5 broken variants. The generator ran 200 seeds plain and 100 cold. 96 measure cases with
    0 REGRESS.
  - The seeded tests found 3 more bugs, all fixed: a stale reveal target, an anchor below the viewport, and
    Stick::Row over unbuilt rows.
  - There are 3 deviations from D455; the architect is ruling on them.
  - Filed #1158 (frame_slot cold allocation) and #1159 (a list_anchor broken variant panics).
  - Verification is running: the kept Claude reviewer, plus a fresh Claude reviewer in the Codex slot (D456).
- IMA-EXTENT started (#1147, #1149) with a Claude engineer as the only writer. It covers finiteness at the producer
  (Blink-style), the D448 budget, class 63 and seed 1000045.
- D457 (architect, on the LWR deviations):
  - The fast path is accepted, provided it uses one edge rule with the slow path.
  - 512 kept rows is rejected (class 37). Each side gets at most 256 rows, held through the prepared pins.
  - A walk above 2V+1 is a budgeted cost.
- D458 (performance-dx-lead) sets the walk limit: ≤ 16,384 runs and ≤ 1M instructions, measured with a 100k-row
  sub-pixel probe.
- LIST-WINDOW-ROWS r2: both verifications passed, so all r1 findings are fixed.
  - #1158 and #1159 predate this change.
  - r3 (the last round) carries D457, D458 and the seek NIT.
  - IMA-EXTENT is paused for it. Its red extent test fails in 32/32 combinations on master. FrGrid at an unknown
    width runs on Taffy's grid, so it can only be guarded at the entry point.
- **LIST-WINDOW-ROWS merged as 330c6d30 (#1154).** r3 passed with both reviewers.
  - Window computation in the D458 probe: 1 run walked (was 46,081) and 84k instructions (was 12.2M).
  - Seeks on an ordinary list: 18 → 0.
  - Issues #1159 and #1160 predate this task. The NITs #1161 and #1162 go to LIST-EXTENT-CAP, which is reopened;
    the architect rules on #1162.
  - IMA-EXTENT resumes as the only writer, with 25 R5 chains still failing.
- **IMA-EXTENT r1** closed all 25 chains, but the cost came to ×1.0143 against D448's ×1.003, so it stopped and
  asked for a ruling.
  - **D460 (architect):** clamp once where a value enters, saturate in release only where an operation can push it
    past E, and guard only the location of a placement. The rest becomes debug assertions. Peers do the same:
    WebKit and Ladybird saturate in `LayoutUnit`, and Servo clamps in `Au`.
  - **D461 (performance-dx-lead, supersedes D448(1)):** ×1.006 against guards off, and a ceiling of ×1.011 against
    pre-IMA-KEYS.
- **LIST-EXTENT-CAP** started, then paused before writing anything (it had only read the brief and planned).
  IMA-EXTENT holds the writer slot until it goes to review. D459 (architect) settles #1162: an edge row never
  spends V.
- **IMA-EXTENT r1** is done and in review with two Claude reviewers, the second filling the Codex slot under D456.
  - Cost: ×0.9975 against the same tree with guards off, and ×1.0018 against pre-IMA-KEYS. Counts are exact.
  - #1149 is resolved. New issues: #1163 (Chrome fr grid), #1164 (Taffy fr expansion, GRID-RATIO), #1165
    (PROTO-CORE) and #1166 (flex_rows release overflow).
  - LIST-EXTENT-CAP resumes as the only writer.
- **IMA-EXTENT r1 review: both reviewers FAIL, in class 63 again.**
  - Claude: child questions are `inner − margins`, and with negative margins they reach 1.8e38, ∞ and NaN in
    release. Own-grid `Track::Px` lengths skip the entry clamp.
  - Codex slot: auto margins, `line_cross`, the overlay span and typed `Lay` lengths are not guarded either.
  - In every case debug panics while release publishes the value.
  - This is a loop (process-loop-breaking §1): each round lists producers and review finds more, D447 → D449 →
    D460 rewrote the rule within one day, and the generator agreed with the bug.
  - The fix rounds are stopped. A fresh architect is researching a design that closes the class
    (`docs/research-2026-12-13-layout-extent-root.md`): a membrane at the node boundaries, a saturating type, or a
    hybrid, with WebKit, Ladybird, Servo, Taffy, Yoga and Flutter as peers.
  - Result:
    - **D462** (architect, supersedes D460) puts the bound on the channels: one `admit` on each of the three,
      enforced by the newtypes `Asked`, `Sealed` and `Published`. The producer guards and the debug-only crossing
      checks are deleted. The referee feeds hostile magnitudes to every field, with exhaustive destructuring, and
      checks that debug and release agree bit for bit. ADR-0055 §7 is rewritten.
    - **D463** (performance-dx-lead, supersedes D461) sets the budget at ×1.008 (target ×1.006) and a ceiling of
      ×1.013 against pre-IMA-KEYS. It is measured on the dist profile with 7 runs per arm.
  - IMA-EXTENT is parked, and the new task **IMA-MEMBRANE** takes over its claims and #1147. Its handoff is
    `docs/m10/ima-membrane-handoff.md`. A fresh engineer starts once LIST-EXTENT-CAP goes to review.
  - The loop is recorded in the table in `docs/process-loop-breaking.md` §3.
- **LIST-EXTENT-CAP r1** (cap, #1161, #1162/D459).
  - Tree 324,912 B (was 1.45 MB); peak heap 11.75 MB in both halves; 0 REGRESS.
  - Both reviewers gave a provisional PASS. `/Volumes/Build` hung (an `ls` of agents/ blocks), so their repros did
    not run.
  - Claude's PLAUSIBLE finding: the D451 C4 checks for follow-end, a loan across an eviction and a pin step are
    missing.
  - New PERF-DX issues: a reorder or lend commit bypasses the cap (class 9), and leaf capacity can exceed MAX.
  - #1168 is rehomed to IMA-MEMBRANE.
- **IMA-MEMBRANE r1** (fresh Claude engineer `b4724c0f`).
  - All code is written: `admit`, Asked/Sealed/Published, entry clamps, Lay `Px`/`Fraction`, fixed-point sites,
    the R-a to R-d referees, the 10 review escapes, and the `cfg(gui_admit_identity)` arm.
  - Nothing is compiled yet, because of the volume hang.
- **2026-12-16: cove request, window drag areas.**
  - Filed as task WINDOW-DRAG (engine lane, cap 3) with an architectural issue.
  - An architect is researching the API and the mac mechanism (GPUI, Zed, winit, Chromium app-region) and records a
    Dnnn plus `docs/research-2026-12-16-window-drag.md`.
  - origin/master has diverged from local master: 14 commits from the user's other sessions (TitleBar::Unified,
    WindowHooks, toaster_at, chatcn features, 8f6ad4f7..bc24568a) against 57 local commits that were never pushed.
    - Overlapping files: gui `app.rs`, `focus.rs`, `gpu/mod.rs`, `window.rs`, and `decisions.tsv`.
    - origin's D338 (chatcn features) collides with local D338 (relax). It needs a renumber to the next free Dnnn.
  - Task ORIGIN-SYNC merges origin into local first, with no rebase and no force push, so WINDOW-DRAG builds on
    TitleBar::Unified. Then master is pushed and cove gets the hash.
  - Everything is blocked on the `/Volumes/Build` hang, which has lasted since 2026-12-13; now even its root
    hangs.
- **ORIGIN-SYNC: merged as 9f120585** (parents 6df075fa, bc24568a). Decision rows D459-D465 went in first as
  6df075fa. Origin's D338 is renumbered D466 in decisions.tsv and in chatcn's `Cargo.toml` and `lib.rs`. Local is
  59 commits ahead of origin and 0 behind, so the push will be a fast-forward. The push waits only on
  `SHADCN_RS_AGENT=ORIGIN-SYNC tools/check.sh`, after the drive is replugged.
- **ORIGIN-SYNC pushed** per D467 (the owner waived the check for one push): origin/master went bc24568a →
  9f120585 as a fast-forward, and local and origin are now 0/0. `tools/check.sh` on this merge is still owed once
  the drive is back; ORIGIN-SYNC stays active until it passes.
- **TABLE-LAYOUT started** (owner 2026-12-16, "let fix the TABLE-LAYOUT"). It covers #290 and the cove report of
  chatcn markdown table overflow, under D352: one CSS Tables 3 auto-layout container.
  - Fresh Claude engineer `e9c5d4e0`.
  - Phase A now: research, the ADR-0027 section, the algorithm in new files, red tests, and the shadcn/chatcn
    rewrites. It stays out of files that IMA-MEMBRANE has edited.
  - Phase B (wiring the hooks into the engine, `style.rs`, the gates) comes after IMA-MEMBRANE merges.
- **D469–D471** (owner, 2026-12-16): ship without the build gate while the volume is hung.
  - ae3c0df8 is the #1175 chatcn fix. It passed cove's `cargo check` on 4 features. Cove pins it.
  - 93b83476 is LIST-EXTENT-CAP.
  - Both are committed but not pushed yet. They push after cove's app check passes.
  - IMA-MEMBRANE and TABLE-LAYOUT go in as one commit once Phase B is written, with no compile.
  - D470: no side line on bc24568a. Cove ports its `on_layout` calls instead.
  - `tools/check.sh` runs on all of these once the drive is back.
- **Resume after the replug:**
  - Send "continue" to `b4724c0f`.
  - The LIST-EXTENT-CAP reviewers (`a8994df0004c58346`, `a7d045ac71976c0bd`) rebuild and run their repros, then
    the round decision is made.
- Order now: HANDLE-WORKLIST → IMA-INTRINSIC → IMA-KEYS → IMA-GATES → GRID-RATIO →
  L2F-ITEMS-*.
- Build volume cleanup: removed the build dirs of 14 done tasks (28 -> 79 GiB free).
- Order now: L2F-BASELINE → SCROLL-OUTPUTS → ON-LAYOUT-REMOVE r2 → HANDLE-WORKLIST → RATIO → IMA-INTRINSIC → IMA-KEYS
  → IMA-GATES → L2F-ITEMS-*.
- Order now: LIST-OUTPUTS-PORT → ON-LAYOUT-REMOVE → HANDLE-WORKLIST → L2F-BASELINE → RATIO → IMA-INTRINSIC → IMA-KEYS
  → IMA-GATES → L2F-ITEMS-*.
- (older) Order: LIST-OUTPUTS-END → L2F-FIX r2 → LIST-OUTPUTS-PORT → ON-LAYOUT-REMOVE → HANDLE-WORKLIST → IMA-TRACE →
  L2F-BASELINE → RATIO → IMA-INTRINSIC → IMA-KEYS → IMA-GATES → L2F-ITEMS-*.
- Next L2F order: L2F-FIX (1034, 1040) → IMA-TRACE → L2F-BASELINE (6.3-astra) → IMA-INTRINSIC (6.3-astra) →
  IMA-KEYS (6.3-astra) → IMA-GATES → L2F-ITEMS-ENGINE → ports.
- Next: the L2F split, then the rest of tier 3 (LIST-THREAD-SPAWN,
  SCROLL-OVERFLOW-RANGE, SCROLLBAR-GUTTER, ...), then tier 4.
- Perf-dx D379–D382: 827 baseline moved (measures.tsv, D283 named); 989 → 1001 APPEND-ALLOC (engine, next after
  TREE-GREEN-3: append allocations rise with n, suspect 3a476797) and 1002 FIELD-OBS-OPS (after it).
- Section 1: 26 issues resolved 2026-12-11 (269 waits on HEAD-SCROLL-FAILS).
- PM rulings D342–D347 (docs/m10/pm-rulings-2026-12-11.md): 289, 915, 916, 924 closed; SPIKE-WEB after tier 4,
  before chatcn; 898 after the tier-3 telemetry tasks; LIST-HEAP-GROWTH moves right after TREE-GREEN-2;
  SHAPE6-FLOORS after tier 2; chatcn last, ask the user first.
- D348 (the user): BUILD-SPEED 966–971 un-parked; tasks 2–5 run right after HEAD-SCROLL-FAILS.
- Architect rulings D349–D365 (docs/m10/arch-rulings-2026-12-11.md): 696, 960 closed; ADR-0041 accepted with
  amendments; 15 new tasks, run after tier 2 in this order: DOC-RULES, TOKEN-NO-STYLE-CHECK, VIEWPORT-ESTIMATE,
  RTRACE-OWNER, LIST-CONTENT-INSET, TABLE-VIEW, API-TEXT-LAY, API-BIND-FORWARD, API-PARTS, COLD-REMOUNT,
  TABLE-LAYOUT, BACKDROP-ROOTS, GLIDE-ROW, CHART-VIEWPORT, ELLIPTICAL-INNER-CORNERS. 972–974 wait on BUILD-BENCH.


This is a triage. I read every open entry in `docs/issues.tsv` and checked the cited code with grep and git. I ran no tests, so each "fixed" verdict rests on code and git evidence, not a test run. The file now holds 404 open issues, not 395. Issues 966–974 (BUILD-SPEED) were filed after your count.

Sizes: S ≈ 1.5 h, M ≈ 3 h, L ≈ 6 h. These include review: about 1 h for engine tasks, about 0.5 h for port tasks.

## 1. Close without work (27 issues)

Run `guard.py resolve N <verdict> "<reason>"` for each.

**Fixed (14)**

| # | Reason |
|---|---|
| 630 | `BoundWrite` and `Mount<Closure>` are gone from `crates/gui/src` (grep finds none). GUI-MONO-1B is done (D264, D269). |
| 821 | `python3 tools/score.py` reports legacy sites 0. `crates/gui/src/profile/tally.rs` no longer contains `Why::` or `Rendered`. |
| 670, 671, 674 | The word `Rendered` no longer appears anywhere in `crates/chatcn/src`, and score reports 0 legacy sites. |
| 939 | Its failures were other agents' dirty trees on 12-10. The paths are now committed (HIT-TABLE r2). `NameDelta` is in `docs/api/gui.txt`. A reviewer can confirm with one `tools/check.sh` run. |
| 691, 705, 706, 713, 714 | These were compile errors in chatcn batches that were still in progress on 12-08 and 12-09. The files are now committed on a clean tree (`52bf39ae`, `9e333201`, `6c7ac438`), and the merger gates on `cargo check`. |
| 724, 725, 726 | These were rustfmt complaints about uncommitted chatcn files. The files are committed clean (`52bf39ae`). |

**Superseded (9)**

| # | Reason |
|---|---|
| 28 | D266 and LIST-COORDS (done): a one-row shift places the entering row plus 2, with 0 offset writes. This meets the frame-side counters. |
| 6 | This is a pointer to P12. D266 and D272 (ADR-0048) cover list coordinates. The remaining f64 question is issue 696, in section 2. |
| 117 | The 2 MB/hour budget is replaced by D310 (500 KB per minute, 125 MB per day) and D328 (frames blob v3). |
| 254, 260 | These describe `crates/shadcn/examples/app`, which D178 removed (`b4bf7b87`). |
| 626 | D340 allows one writer. The launcher already keys each agent's target dir (`tools/bin/target-dir`). |
| 194 | By its own text it is optional unless a profile shows the parent lookup is hot, and 4/2 is within D128. |
| 812, 917 | Windows-only. D302 says no Windows fixes until an issue is reported from that OS. |

**Duplicate (4)**

| # | Reason |
|---|---|
| 692 | Identical to 941: the same `restyle.rs` `range_append_measure` failure, `[7,7,7]`. |
| 937 | Duplicate of 970 (BUILD-SPEED B6 BUILD-DISK, which includes the sweep of finished agent dirs). |
| 269 | `motion::tests::same_clock_seeded_retargets_leave_only_future_runs` is in 959's list of 19 failing tests. Close it when HEAD-SCROLL-FAILS makes that test green. |
| 506 | Duplicate of 656. `on_key_up` and `KeyEvent.repeat` landed in `10ac59a6`, so only the chatcn adoption remains. |

## 2. Needs an owner decision (30 issues)

| # | Decision needed | Owner |
|---|---|---|
| 61 | A reactive-core rule that attributes a write to its turn's owner window (ADR-0034/0036 amendment). It unblocks the task RTRACE-OWNER (L). | architect |
| 74 | Per-axis corner radii in `Corners` and the RoundedRect, Band, Superellipse and Gradient shaders. Repro: the `#[ignore]` test `unequal_borders_inset_each_corner_axis_on_its_own`. | architect |
| 126 | Accept or reject ADR-0041, the generic cold referee. | architect |
| 290 | A shared intrinsic column-sizing pass across table header, body and footer. Today each row owns its own grid. | architect |
| 363 | A virtual-list content inset contract covering extent, row offsets, anchors and visibility. | architect |
| 473, 474, 475, 797 | API unification: compound-part syntax, `Bind`/`Styled` forwarding, `text` taking `IntoValue`, and a machine check that primitives carry no styling. Issues 798 and 800 become tasks after this decision. | architect with performance-dx-lead |
| 253 | The API shape of a shadcn table adapter for background (async) views. | architect with performance-dx-lead |
| 258 | The `ChartXy` pan/zoom viewport contract. | architect |
| 696 | f64 placement inside rows taller than 2^16 px (ADR-0026), or a supported bound for D255. Test: `list_anchor_enough_room_after_a_very_tall_row_preserves_the_trigger_centre`. | architect |
| 774 | Model logical backdrop roots separately from physical layers. | architect |
| 960 | Make the hit tables slot-addressed (ADR-0046) so a list window shift costs O(rows entering). | architect |
| 832 | The startup viewport estimate (`FIRST_VIEWPORT=600`) against retained overscan. | architect |
| 661 | The window-aware retargeting design for `glide_to_row` (D244 §3a). | architect |
| 972, 973, 974 | BUILD-SPEED B4 (gui dev-depends on itself), B5 (Forge value) and B7 (gui split, only if G1 is still missed). | architect |
| 919, 601 | Document the `Measure::measure` rule in ADR-0019/0014 (919). Add failure class 46, "flattened identity collision" (601). Both are S doc tasks once the architect rules. | architect |
| 664 | Whether and when to start the WEB spike (ADR-0047 is parked). | product-manager |
| 289 | Whether to port the 261 unmapped React examples (`react/missing.tsv`) as scope. | product-manager |
| 898, 915, 916, 924 | These are parked by D330 and D334. Confirm they stay parked, or schedule them. Your 12-11 "finish every issue" directive may override. | product-manager, performance-dx-lead |
| 737 | Whether the D265 +3% gate is per batch or cumulative. | performance-dx-lead |
| 695 | A quiet-machine timing of the opening frame of an item-aligned Select over about 1,000 rows. This is an action, not a design question. | performance-dx-lead |
| 631 | Split chatcn into family crates, or serialize chatcn compiles. B1 BUILD-GATE (issue 971) may make this moot. | architect |

**Tasks that start only after these decisions.** Each is conditional, with a rough size:
- RTRACE-OWNER (61), L
- ELLIPTICAL-RADII (74), L
- TABLE-INTRINSIC (290), L
- LIST-CONTENT-INSET (363), M
- API-UNIFY (473–475, 798, 800), L; TOKEN-NO-STYLE-CHECK (797), S
- TABLE-ADAPTER (253), L; CHART-VIEWPORT (258), L
- TALL-ROW-F64 (696), M; BACKDROP-ROOTS (774), M
- WINDOW-SHIFT-HITS (960), L
- VIEWPORT-ESTIMATE (832), S
- GLIDE (661), M; WEB-SPIKE (664), M
- BUILD-SELF-DEVDEP (972), BUILD-FORGE (973), BUILD-GUI-SPLIT (974)
- VERDICT-REACT-COVERAGE (289), L
- DOC-RULES (919, 601), S

## 3. Ordered task batches (non-chatcn, 55 tasks, 178 issues)

Order is by highest class in the task: systemic, then architectural, then long-term, then minor. Within a tier, tasks that unblock others come first.

### Tier 1: systemic

| # | TASK-NAME | Lane | Issues | Main paths | Size |
|---|---|---|---|---|---|
| 1 | HEAD-SCROLL-FAILS (running; closes 269) | engine | 959, 964 | `crates/gui/src/layout/place.rs`, `list/`, `scroll.rs` | L |
| 2 | BUILD-BENCH | tooling | 967 | `tools/buildbench.sh`, `docs/m10/build-speed.tsv` | S |
| 3 | BUILD-GATE | tooling | 966, 971 | `tools/bin/cargo`, `tools/link-gate.py`, `.claude/guard/guard.py` | M |
| 4 | BUILD-REVIEW-SHARE (with CHECK-SLIM) | tooling | 968, 969 | review skill, reviewer agent file, `tools/check.sh` | M |
| 5 | BUILD-DISK | tooling | 970 | `tools/`, `.claude/guard` | S |
| 6 | TREE-GREEN-2 (verify each first, since 1 may fix some) | engine | 845, 938, 941, 961, 636, 827 | `crates/gui/src/interact.rs`, `layout/referee/frame_slot.rs`, `tests/restyle.rs`, `compositor/replay.rs`, `tools/measures.txt` | M |
| 7 | TOOLCHAIN-STALL | tooling | 684 | `tools/check.sh`, rustc-info read | S |
| 8 | FIELD-DELTA-MEASURE (bisect nondeterministic AppData send) | engine | 925 | `crates/gui-telemetry`, `crates/gui/src/profile/wire.rs` | M |
| 9 | L2-COUNTS (count class; 92 needs a performance-dx-lead budget) | engine | 95, 96, 97, 98, 99, 91, 92, 100 | `crates/gui/src/layout/engine/{stack,cache,flex,grid,sizing}.rs` | L |
| 10 | NOVA-CODE-WRAP | engine | 314 | `crates/gui/src/text`, `layout/field.rs` | M |
| 11 | SHAPE6-FLOORS | port | 467 | `crates/shadcn/src/{input_otp,questionnaire,code_block,number_field}.rs` | M |

### Tier 2: architectural (no decision needed)

| # | TASK-NAME | Lane | Issues | Main paths | Size |
|---|---|---|---|---|---|
| 12 | L2F-ITEM-FIELDS (D076 point 5; callers move per family) | engine | 78, 101 | `crates/gui/src/style.rs`, `layout/engine/{flex,grid}.rs`, shadcn callers | L (about 8 h) |
| 13 | PLOT-MARK-RADIUS | engine | 362 | `crates/gui/src/chunk/plot.rs`, `crates/shadcn/src/chart.rs` | M |
| 14 | FIELD-QUALIFIED-NAMES | engine | 118 | `crates/gui/src/component.rs`, `once.rs`, `profile/` | S |

### Tier 3: long-term

| # | TASK-NAME | Lane | Issues | Main paths | Size |
|---|---|---|---|---|---|
| 15 | LIST-HEAP-GROWTH (2.3 MB per 50 wheel steps, so a possible leak; do first) | engine | 34 | `crates/gui/src/list/`, `testing.rs`, `heap.rs` | M |
| 16 | TELEMETRY-DATA-LOSS (901 is the confirmed loss; 900, 902, 903 are the same spool area) | engine | 901, 900, 902, 903 | `crates/gui-telemetry/src/{window,rum,worker,spool}.rs` | M |
| 17 | LIST-THREAD-SPAWN (`std::thread::spawn` at `list/view.rs:377` becomes `gui::spawn`) | engine | 33 | `crates/gui/src/list/view.rs`, `port.rs` | S |
| 18 | SCROLL-OVERFLOW-RANGE (ADR-0042 has landed) | engine | 148 | `crates/gui/src/layout/place.rs` | M |
| 19 | SCROLLBAR-GUTTER (also clears the shared MessageScroller verdict floors) | engine + port | 172, 400, 464, 715 | `crates/gui/src/layout`, `crates/shadcn/src/message_scroller.rs` | M |
| 20 | STEADY-LIST-HOOK | engine | 922, 923 | `crates/gui/src/list/virtual_list.rs`, `interact.rs` | M |
| 21 | PLOT-HOVER-PERF | engine | 955 | `crates/gui/src/chunk/plot.rs`, `series.rs` | S |
| 22 | HIT-INDEX-CONTENTION | engine | 962 | `crates/gui/src/clip.rs` | S |
| 23 | ALLOC-LAYOUT-COMMIT | engine | 55, 642, 643, 644, 645, 646 | `layout/engine/flex.rs`, `component.rs`, `layer.rs`, `gpu/arena.rs`, `crates/shadcn/bench.rs` | M |
| 24 | ALLOC-RETENTION | engine | 125, 649, 650, 651, 710, 780 | `chunk/timing.rs`, `gpu/mod.rs`, `gpu/frame.rs`, `access.rs`, `crates/shadcn/src/code_block` | M |
| 25 | BENCH-QUIET (quiet machine only; no review) | perf-dx | 179, 723, 764, 909, 934 | `bench.baseline.json`, `engine/disposal_cost.rs`, `bench.sh` | M |
| 26 | GRID-DIRTY | engine | 189 | `crates/gui/src/layout/engine/grid.rs` | M |
| 27 | STY-FIELDS-FOLLOW | port | 261, 262, 263 | `crates/shadcn/src/{dialog,accordion,navigation_menu}.rs`, `verdict/run.sh` | M |
| 28 | NSH-REFEREES | engine | 556, 557, 558 | `crates/gui-pbt`, `crates/gui/src/list/` | L |
| 29 | DESIGN-MIXED-GROUPS | port | 799 | `crates/shadcn/src/design.rs`, `tests/theme_reactive.rs` | M |
| 30 | SCALE-DELIVER-MEASURE | engine | 833 | `crates/gui/src/layout/patch.rs` (`receives_geometry`) | M |
| 31 | SCROLL-CLAMP (with the stale doc in 953) | engine | 963, 953 | `layout/place.rs`, `scroll.rs`, `events.rs` | S |
| 32 | TELEMETRY-CLASS26 | engine | 927, 928, 929, 930 | `profile/record.rs`, `wire.rs`, `gui-telemetry/encode.rs` | M |
| 33 | HIT-TABLE-REFEREE (judge endpoints by content) | engine | 965 | `crates/gui/src/paint.rs` (`tables_differ`) | S |
| 34 | GUI-MONO-DEBT (burn-down in batches; ceilings only go down) | engine | 755 | `tools/edgescan/allow.tsv`, 157 files | L (about 10 h) |

### Tier 4: minor

| # | TASK-NAME | Lane | Issues | Main paths | Size |
|---|---|---|---|---|---|
| 35 | REACTIVE-NITS | engine | 31, 38, 54, 560, 606, 35 | `layout/patch.rs`, `port.rs`, `mailbox.rs`, `reactive/selector.rs`, `list/each` | M |
| 36 | ENGINE-TEST-HYGIENE | engine | 629, 628, 245, 94, 5 | `engine/frame.rs`, `gui-telemetry/lib.rs`, `layout/patch.rs`, `examples/stress` | M |
| 37 | GENERATOR-EDITS | engine | 177, 199, 204, 205, 806 | `crates/gui/src/layout/referee`, `crates/gui-pbt` | M |
| 38 | CANVAS-NITS | engine | 947, 948, 950 | `crates/gui/src/gpu/path/outline.rs`, `canvas/`, `gpu/tests.rs` | M |
| 39 | TEXT-CLUSTER (with 455 and 378) | engine | 933, 935, 951, 455, 378 | `crates/gui/src/text/` | M |
| 40 | HIT-SCALE | engine | 912, 913, 914 | `layout/place.rs`, `crates/primitives/src/{splitter,hover}.rs` | M |
| 41 | REPLAY-FRAME-NITS | engine | 858, 859, 860, 907, 908, 952 | `compositor/replay.rs`, `app.rs`, `window.rs` | M |
| 42 | FIELD-REC-NITS | engine | 130, 147, 164, 852, 896, 897, 879 | `compositor/replay.rs`, `gpu/mod.rs`, `tools/field_profile.py`, `tests/flow_content.rs` | M |
| 43 | DOC-HOUSEKEEPING | port | 272, 215 | `docs/adr/0026-*`, `docs/adr/0013-*`, verdict raster | S |
| 44 | LINT-GUARDS | engine | 41, 768 | `crates/gui/tests/component_lints.rs` | S |
| 45 | APP-GAPS (library gaps from the old app; 251 and 255 are shadcn API, 252 and 257 are `Scenario`, 259 is the `decorative-row-with-position` diagnostic, now at `layout/write.rs:877`) | port | 251, 252, 255, 256, 257, 259 | `crates/shadcn/src/{select,menu,dialog}.rs`, `crates/gui/src/testing.rs` | M |
| 46 | INPUT-LINE-CENTRE | engine | 187 | `crates/gui/src/layout/field.rs:134` | S |
| 47 | VERDICT-VEGA-S9 (105 may need `Div::awake`) | port | 174, 196, 203, 679, 267, 313, 105 | `crates/shadcn/src/{field,item,tabs,select}.rs` | M |
| 48 | AUDIT-REMOUNT (`dynamic_view` remounts and may lose state) | port | 270 | shadcn library `dynamic_view` sites | M |
| 49 | VERDICT-SERA-CASE (uppercase labels) | port | 537, 538, 544, 549 | `crates/shadcn/src` label and capitalize | S |
| 50 | VERDICT-SERA-CONTROLS | port | 533, 546, 548, 539, 541, 540, 543, 542 | `badge.rs`, `toggle.rs`, `radio_group.rs`, `input_otp.rs` | M |
| 51 | VERDICT-SERA-REST | port | 517, 532, 534, 535, 536, 545, 547 | `accordion.rs`, `calendar.rs`, `select.rs` | M |
| 52 | VERDICT-MIRA-1 | port | 386, 387, 388, 390, 392, 393, 394, 395 | `alert.rs`, `breadcrumb.rs`, `calendar.rs`, `code_block`, `input_group.rs` | M |
| 53 | VERDICT-MIRA-2 | port | 398, 399, 401, 402, 403, 405, 406 | `item.rs`, `message.rs`, `number_field.rs`, `sidebar.rs`, `tabs.rs` | M |
| 54 | VERDICT-RHEA | port | 492, 499, 510 | `input_otp.rs`, `sidebar.rs`, `spinner.rs` | S |
| 55 | VERDICT-LUMA | port | 468, 469 | `avatar.rs`, `combobox.rs` | S |

## 4. CHATCN section (paused by the owner; run last)

12 chatcn issues are already closed in section 1: 670, 671, 674, 691, 705, 706, 713, 714, 724, 725, 726 and 506. 169 remain in tasks, plus issue 631, which is in section 2.

**Gaps that have since landed in gui.** Several issues say gui lacks a feature that gui now has:
- Foreground blur: `Filter::Blur` (GUI-FX-BLUR).
- Dotted, dashed and wavy decoration (GUI-FX-STROKE).
- Wheel modifiers, key-up and repeat, smooth `scroll_to` (`10ac59a6`).
- `aria_busy`, `lang` and `aria_sort` on `Div`.
- Sticky positioning (ADR-0045).

Those issues are now adoption work, grouped in CC2.

**Likely still true.** `Position::Fixed`, `on_double_click`, `aria_controls` and `open_url` do not exist in gui.

| # | TASK-NAME | Lane | Issues | Size |
|---|---|---|---|---|
| CC1 | CHATCN-HELPERS (already planned) | port | 415, 426, 431, 450, 487, 574, 605, 610, 611, 762, 763 | M |
| CC2 | CHATCN-ADOPT-LANDED-GUI | port | 317, 408, 410, 420, 459, 486, 494, 507, 514, 566, 607, 654, 655, 656, 657, 658, 662, 663, 672, 682, 685, 702 | L |
| CC3 | CHATCN-CHECK-DEBT (strict clippy; also reruns the cleanup for the closed compile errors) | port | 652, 729 | M |
| CC4 | CHATCN-B01-B03 | port | 337, 338, 344, 345, 346, 348, 349, 365, 409, 413, 414, 416, 432 | M |
| CC5 | CHATCN-B04-B05 | port | 294, 295, 298, 301, 302, 304, 305, 306, 307, 371, 372, 373, 374, 376 | M |
| CC6 | CHATCN-B06-B09 | port | 417, 318, 419, 421, 422, 425, 453, 466 | M |
| CC7 | CHATCN-B10-B12 | port | 493, 496, 458, 460, 442, 443, 444, 446, 447, 448 | M |
| CC8 | CHATCN-B13-B14 | port | 488, 491, 502, 504, 508, 511, 477, 479, 480, 482, 483, 509 | M |
| CC9 | CHATCN-B16-B17 | port | 525, 529, 530, 528, 550, 551, 552, 553, 554, 555 | M |
| CC10 | CHATCN-B18 (601 is the architect's doc item) | port | 568, 592, 593, 597, 598, 599, 600, 601, 602 | M |
| CC11 | CHATCN-B19 | port | 563, 564, 565, 576, 580, 581, 582, 583, 584, 585, 587 | M |
| CC12 | CHATCN-B20 | port | 571, 572, 573, 575, 596 | M |
| CC13 | CHATCN-B21-B22-B24 | port | 604, 617, 618, 619, 620, 621, 622, 633, 634, 689, 690 | M |
| CC14 | CHATCN-F-SHADCN (popover and dialog setters, icons, reduced-motion fades) plus 805 | port | 275, 276, 277, 278, 280, 805 | M |
| CC15 | CHATCN-PLATFORM-ASKS (blocked until the product-manager rules, then split into 2 or 3 tasks; macOS only per D302) | engine | 296, 335, 353, 354, 355, 369, 375, 381, 418, 423, 430, 439, 440, 441, 445, 449, 461, 489, 490, 526, 567, 609, 686, 687, 688 | L (about 18 h) |

The platform asks cover file drop, pickers and dialogs, audio, notifications, webview, IANA time zones, map tiles and URL open.

## 5. Totals

| Item | Count |
|---|---|
| Open issues now | 404 |
| Closed without work | 27 (fixed 14, superseded 9, duplicate 4) |
| Needs an owner decision | 30 issues; they unblock about 17 conditional tasks |
| Non-chatcn tasks | 55 covering 178 issues |
| Chatcn tasks | 15 covering 169 issues |
| Conditional tasks (after decisions) | about 17 |
| Total tasks | about 87 |

Rough task-hours, all single-writer, so about 35–40 working days:
- **Non-chatcn:** about 167 h.
- **Conditional (after decisions):** about 60 h.
- **Chatcn:** about 65 h, including about 18 h of conditional platform work.
- **Total:** about 290 h.

**Notes for the orchestrator**
- Run BUILD-SPEED tasks 2–5 straight after HEAD-SCROLL-FAILS. Builds cost 42.7 h of waiting since 12-08, and every later task pays that cost.
- `score.py` already warns that engine debt rose from 20 to 31. D115 asks for an engine task before more ports. That is why tier 1 is engine-first.
- Tasks 25 and 12 need a quiet machine (load below 10 CPUs).
- D330 (telemetry wrap-up) and D334 park several FIELD and GPUI issues. I scheduled only the confirmed-loss and class-26 ones. The rest sit in task 42 and the decisions in section 2.

Relevant files:
- `/Users/firegroup/projects/shadcn-rs/docs/issues.tsv`
- `/Users/firegroup/projects/shadcn-rs/docs/decisions.tsv`
- `/Users/firegroup/projects/shadcn-rs/docs/m10/build-speed-plan-2026-12-11.md`
- `/Users/firegroup/projects/shadcn-rs/docs/m10/hit-table-incremental-head.log`