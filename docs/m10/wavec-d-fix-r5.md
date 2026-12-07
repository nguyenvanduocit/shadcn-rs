# Wave C (d) — fix round 5 (root cause; no round cap). Reviews r4: Codex FAIL 6 (/tmp/m10/wavec-d-codex-r4.md), Opus PASS with nits N1–N4 (confirmed: no property write skips the change log; devtools rerun bounded with an error, keyed to the right commit; ring memory grows with changes). I take Codex 1–6 plus Opus N1 and N2 as important (N1 = a second hit rule; N2 = Codex 4). Rules: /tmp/m10/rules.md, AGENTS.md (cite evidence).

## A. Identity through dispatch (Codex 1, 6)
The presented snapshot names a target by path key AND owner (component instance); hit_in returns the full HitTarget and dispatch validates it against the live tree: same path but different owner → the event is not delivered to the replacement (dropped, as Chrome drops an event whose target node was removed; cite). Named devtools actions verify the displayed target is the named node before dispatch, else return an error naming what is shown there (no "covered by" click). Tests: same-path remount between present and dispatch (fixture interact.rs:5643) → B not activated; two buttons swapped in a pending commit → named click errors, nothing pressed.

## B. The snapshot follows the frame actually on screen (Codex 2, 3)
Publish a frame's snapshot when the display boundary reports it presented (ADR-0015 presentation timing; gui-display's display-link / present feedback from D1), not when queue.present returns. The ring keeps the displayed snapshot until a successful replacement is presented — failed presents never evict it; tables(A) never falls back to a different frame (a missing frame is an error path that routes nothing, tested). Evidence: Chromium viz presentation feedback / SurfaceAggregator keeps the last activated frame; Android SurfaceFlinger latch. Tests: present B queued but not yet reported → click on A's rounded corner follows A; five failed presents → wheel and click both route by A.

## C. One hit rule, no exception (Opus N1)
Delete clip::chain_keeps and the laid-out coverage path: before the first present, hit_in runs on a HitView with no stages built from the laid-out frame (one function). interact::hit goes through it. Fix ADR-0015's wording to match. Test: input before the first present inside a 3× filtered layer follows the same rule as after (no 0.42 vs 0.55 split) — or, if before-first-present must use canvas pixels because no layer exists yet, state that in the ADR and test it.

## D. Cost proportional to what changed (Codex 4, 5; Opus N2)
- Properties: copy only the entries the change log lists into the reused buffer (implement clone_from / an apply-changes method; no derived default). Test: 20,000 entries, one radius change → bytes copied and allocations O(1) per frame (count both), during a compositor scroll too.
- Hit sampling: evaluate the sampling chain bottom-up over the distinct texel set per level (memoize per level), so cost is O(sum of distinct texels per level), not 4^levels. Test: Codex's 12 alternating 2×/½× layers → visits ≤ a bound near the distinct-texel count (576), result equal to the recursive version.

## E. Nits
N3: devtools reruns in a stopped live window time out with an error, not a silently dropped answer. N4: give the older-frame effect tree its own test (or take it from the stamped frame).
Update ADR-0015/0016 and open-issues §5.14(b).

Each fix: a test failing without it. Checks: fmt own files; clippy -p gui (own files); cargo test -p gui --lib -- clip interact devtools compositor gpu::; --test presented_routing --test compose_alloc; GUI_COLD_CHECK=1 same. Report: evidence then per section fix + test.
