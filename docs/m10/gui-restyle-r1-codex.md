# GUI-RESTYLE round 1 Codex review

**FAIL.** Two exit regressions reproduced on run-once `show` rows in both plain and cold modes.

## IMPORTANT 1 — a parent-supplied exit disposes the row immediately (classes 15 and 3/19)

`Element::restyle` stores the exit in the replay list (element.rs:1103). At removal, `exit_until` decides the row's lifetime from `common.style.motion` (component/presence.rs:54). The parent's resolved exit is missing from that decision. The row's unmount callback runs at the start of a two-second fade, so its state is already gone if it revives. Checking only that a frame still contains the named row misses this failure.

Repro run: `cargo test -p gui --test poc_codex_rs exit_supplied`, then the same command with `GUI_COLD_CHECK=1`. The test mounted a named row with an unmount callback under `show`, enabled motion, settled, hid it, and inspected the first exit frame. Both runs kept the owner alive for a directly set `duration_ms(2000.0).exit_animation(Animation::exit().fade(0.0))`. Both ran the callback immediately when the identical setters were in a static parent restyle.

## IMPORTANT 2 — an identity restyle suppresses a fixed exit fade (class 15)

`leaving_copy` promotes the fixed exit to the leaving row's active animation (component/presence.rs:102). The frozen replay fast path returns the entire previously resolved style (layout/binding.rs:734), discarding this engine-authored change along with it. The row remains visible during the exit but its compositor fade never starts.

Repro run: `cargo test -p gui --test poc_codex_rs fixed_exit`, plain and with `GUI_COLD_CHECK=1`. A white 12 px row under `show` declared a fixed two-second fade. In both runs the first exit frame had `row.moving.is_some()` for the control. Adding only `.restyle(|s| s)` gave `None`. The existing frozen-row scenario checks height and binding count, which both miss the lost animation.

## NIT — static restyles retain one tracker per placed node (resource cost)

`StyleBinding::get` installs the tracker at layout/binding.rs:782 and retains it after a dependency-free replay. A 64-child scene measured 4 live render nodes with fixed heights and 68 after adding one constant height restyle per child. `static_tracker_cost` produced the same counts plain and cold. The implementation report's carousel, button group, and Sonner mount counters are equal across variants. Those counters measure setups, unmounts, and binding evaluations, while this probe measures retained graph nodes. D143 specifies no byte ceiling.

## Verification

Ran the restyle and seeded integration suites and the separate binding and component library filters plain and with `GUI_COLD_CHECK=1`. Each mode passed all 11 restyle cases, the default seeded sweep, 29 binding-filter tests and 120 component-filter tests, with one existing ignore. The eager variant and the three static-page mount comparisons are evidence from the implementation report. The independent runs used the submitted engine. The temporary repro was deleted.
