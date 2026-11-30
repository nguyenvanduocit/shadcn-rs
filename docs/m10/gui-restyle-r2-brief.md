# GUI-RESTYLE r2: fix brief (orchestrator, 2026-11-30)

## Round 1

The reviews split:
- Codex: FAIL, 2 IMPORTANT (`docs/m10/gui-restyle-r1-codex.md`).
- Claude: PASS (`docs/m10/gui-restyle-r1-claude.md`).

This is an engine-lane task, cap 3, now in round 2. Each fix needs a test that fails without it, run plain and with `GUI_COLD_CHECK=1`.

Both IMPORTANT findings belong to one class: presence reads a node's motion from somewhere other than the style the node actually resolves. Fix that class, not two separate points.

## 1. A parent-supplied exit disposes the row on its first exit frame (classes 15 and 3/19)

**The bug.** `exit_until` (`component/presence.rs:54`) decides the row's lifetime from `common.style.motion`, which is the child's fixed style. An exit that the parent's restyle supplies is missed, so the unmount runs at once.

**Rule.** Lifetime and exit decisions read the node's resolved style, the same one layout and paint use, including the restyle replay. The repro must show the owner kept alive for the whole fade, and must check the unmount callback, not only whether the row is in the frame.

## 2. An identity restyle suppresses a fixed exit fade (class 15)

**The bug.** `leaving_copy` (`presence.rs:102`) promotes the exit to the active animation. Then the frozen replay fast path (`binding.rs:734`) returns the whole style it resolved earlier and drops that engine-written change.

**Rule.** Freezing stops the *user* closures (child bindings and the restyle) from running. It must not discard changes the engine writes to a leaving row: the exit animation, and anything else `leaving_copy` sets. Apply the engine's leaving changes over the frozen user result, or keep them in a separate layer that the replay never overwrites. Choose the simpler.

**Repro.** `row.moving.is_some()` on the first exit frame, with and without `.restyle(|s| s)`.

## Generator

Extend the structure generator with exit rows:
- some rows get a fixed exit, some get a restyle-supplied exit, some get an identity restyle;
- a step hides and revives rows.

The referee checks that the owner is alive while the exit runs and that `moving` is set. A broken variant, presence reading `common.style.motion`, must fail it.

Also close Claude NIT 2:
- generate a plain fixed div with a restyle, not only a component root;
- have the restyle write width or padding.

## 3. A tracker with nothing to track (Codex and Claude NIT; the D143 revisit condition, the performance principle)

**The cost.** A static `restyle` that reads nothing keeps one live tracker per node: 4 live graph nodes become 68 with 64 static restyles. That is per-node work for no gain.

**Fix.** Drop the tracker after a replay that read nothing. Reinstall it when the ops change. Assert the 64-child graph-node count in a test. One toggle stays at 1 binding, and a steady frame at 0.

## 4. Claude NIT 1

Document in `HeldNode` and `StyleBinding::held` that a panicking restyle holds the whole resolved style (D143 rule 1).

## Claims

- Your claims, plus `crates/gui/src/component/presence.rs`, which is added now.
- `tools/measures.txt`: only your restyle line is yours. The data_measure and form_measure lines belong to the ports.

## Rules

- Run `cargo check` after each edit.
- Run only these tests, plain and cold:
  - `restyle`;
  - `seeded`;
  - `--lib binding component presence`;
  - the PORT-form and PORT-data repros:
    - `flow_form::field_parts_follow_validation_text_and_orientation_in_place`;
    - `structure::carousel_auto_height_restores_the_callers_live_viewport_height`.
- Then run `score.py --measure`.
- Add a "Round 2" section to the report and reply. Don't commit.
- If rule 2 needs a presence redesign, stop and say so. It will go to the architect.
