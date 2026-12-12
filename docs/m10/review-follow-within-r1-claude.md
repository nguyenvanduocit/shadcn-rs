# FOLLOW-WITHIN r1 Claude review

**Verdict: FAIL.** One IMPORTANT regression in a chatcn caller. The engine side held under every edge case tried, plain and
cold.

## IMPORTANT 1: a streaming pane drags a reader who scrolled away back to the end when streaming restarts

- **Root cause.** `ScrollHandle` has no way to turn follow on without jumping.
- **Proposed failure class, "a permission toggle that acts".** Does turning a mode on (follow, auto-scroll, live) only
  grant permission, or does it also perform the action it guards when the condition for that action is false?
- **Code path:**
  - `research_progress.rs:946-952`: `follow_while` calls `follow_end_within(2.0)` whenever `live()` becomes true.
  - `scroll.rs:726-738` (`set_follow`): when follow was off, it runs `jumped`, sets `Pending::End` and
    `EndHold::Persistent`.
  - So every change of live from false to true is an unconditional jump to the end. The old code never turned follow on
    for a reader more than 2 px away.
- **Affected panes:** ANSI Output, Reasoning, Artifact Panel and Agent Lanes.
- **Repro** (real ANSI Output, 100 lines; wheel up 100; stop; restart; append 5):
  - Command: `SHADCN_RS_AGENT=FOLLOW-WITHIN cargo test -p chatcn --test repro_follow_within_claude -- --nocapture`.
    Plain and cold give the same result.
  - Restart moves the reader 1504 -> 1604 with no new line. After the append it is at 1699; expected 1504.

## NIT

1. `scroll.rs:699-702`: `follow_end(true)` quietly resets an earlier `follow_end_within(px)` to 0.5 px.
2. `ScrollHandle` has no equivalent of `ListState::set_end_tolerance`. With follow off, `at_end()` answers only at
   0.5 px.
3. The generator in `windowed/tests/list_outputs/tolerance.rs:166-191` is weak. The edit order is fixed and there are
   only 6 seeds. It has no long windowed list, no fractional DPR, no tolerance change while released and no end-space
   edits. The reviewer's own checks of these passed.
4. `hero_terminal_agent.rs`: the boundary changed from `< 16` to `<= 16`. This is sub-pixel.

## Checked and passing (plain and cold)

- **Long windowed lists:** 100k rows, and 10k rows taller than the estimate.
- **Fractional DPR:** 0.75, 1.5 and 2.
- **Tolerance edges:** larger than the viewport, 0, and content shorter than the viewport.
- **Owner changes the tolerance:** narrowing releases; widening while released re-arms; with follow off, `at_end`
  tracks the change.
- **Empty and short lists.**
- **Programmatic moves:** `reveal_child` releases; `scroll_to` inside the tolerance arms; `scroll_to` outside it
  releases.
- **Single test:** release, re-arm, follow-on-growth and both published answers all go through `EndHold::following`.
- **message-scroller:** it has no predicate of its own.
- **Steady frames:** no new allocation.

**FAIL**
