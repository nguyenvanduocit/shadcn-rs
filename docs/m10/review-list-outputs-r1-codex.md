# LIST-OUTPUTS round 1 · Codex review

## IMPORTANT · Releasing a held row moves the reader

In a 100 px viewport with 100 rows of 20 px, hold row 99 at the start with zero margin. Its top lands at 1980 px with 80 px of end space. Issue `set_stick(Stick::Free)` without changing data or geometry. The next frame jumps four rows upward. Free promises to keep the reader's place by the presented anchor.

`ListState::set_stick` at `crates/gui/src/list/virtual_list.rs:2362` sets the spacer to zero because Free has no row target. The clamp in `top_for` then sees a maximum top of 1900. The Free branch of `resolve_space` could retain the space supporting the anchor, but it only runs while the existing spacer is positive.

```
review_free_keeps_reader_position ... FAILED
  left: 1900.0
 right: 1980.0
```

## IMPORTANT · A reply that exactly fits releases its row hold

Give an eight-row list a 100 px viewport and 20 px rows. Hold row 6 at the start with `WhileGrowing` and `then_end`. Grow row 7 from 20 to 80 px. Rows 6 and 7 now fit exactly. Shrink row 7 to 40 px. The reader should still see row 6 at the top because the reply never outgrew the available room. The viewport moves 40 px up instead.

`Stick::space` in `crates/gui/src/list/virtual_list/outputs.rs` saturates the spacer at zero. At `virtual_list.rs:1347`, `resolve_space` uses that zero to switch to End, losing the distinction between exact fit and overflow. The repro recorded the policy at exact fit and the top after shrink.

```
review_exact_fit_then_shrink ... FAILED
  left: (End, 80.0)
 right: (Row { row: 6, key: Some(6), edge: Start, margin: 0.0, hold: WhileGrowing, then_end: true }, 120.0)
```

## IMPORTANT · The pass-limit diagnostic identifies an unrelated effect

Register two watchers on `list.view().top`. The first copies the top into a telemetry signal with no readers. The second alternates between scrolling to rows 0 and 1. Only the second watcher can change the next layout. Start the cycle with a jump to row 1 and render one frame.

`Runtime::wrote_cause` at `crates/gui/src/reactive/runtime.rs:2201` saves the first writing effect, even for a write with no subscribers. It ignores subsequent writers in that pass. `app.rs:1147` attributes the loop to the saved site. The cap works, but its diagnostic directs the owner to the telemetry write.

```
passive=crates/gui/tests/poc_list_outputs_rev.rs:35:19 cycle=crates/gui/tests/poc_list_outputs_rev.rs:36:17
gui: post-layout effect at crates/gui/tests/poc_list_outputs_rev.rs:35:19 reached the 4-pass limit
```

## MINOR · The seeded rows check inherits membership from the frame

`expected` at `crates/gui/src/list/virtual_list/windowed/tests/list_outputs.rs:435` computes each row's top from the fixture's pitch and model offset. It gets the set of rows to check by iterating the children returned by `presented`. If both the live tree and published rows omit an offscreen active pin, the general snapshot comparison can agree. Seed 35 explicitly checks the later duplicate's membership, but steps 13 and 23 do not independently assert that the requested active row 5 remains present. An assertion on the active index would cover those steps without duplicating the prefetch rules.

## Verification

The seeded referee reads frame bounds, labels, keys and focus IDs. Its expected top, extent, wheel count and policy come from the fixture's actions and row model. A focused repro injected a fabricated visible-metadata flag into a real `ListState::derive` while the fixture had no marked row. The seeded test's visibility comparison, reproduced from line 675, agreed before injection and rejected the result afterward.

```
review_fabricated_visibility ... FAILED
  left: (false, true, true)
 right: (false, true, false)
```

This mutation exercised the projection and model comparison in the temporary repro. A separate attempt to mutate the publisher inside the original seeded binary stalled before test execution under LLDB and was stopped.

The batch in `Outputs::publish` and the equality check in `Signal::set` give each of the five outputs its own dependency. The contract fixtures cover a panicking owner, disposal of a queued owner, same-frame feedback, metadata-only edits, duplicate focus, edge wheels and plain-scroller release and re-arm. The API snapshot includes the tracked reads, projection, stick command and policy types, and `ScrollHandle::follow_end(bool)`.

The 16:41 measure records for `e3f8bfea` show zero resting setups, unmounts, bindings, hover lookups and list measurements. STEADY-INSTR recorded zero placements, recorded nodes and resolve visits at both 1,000 and 100,000 rows. The separate owner-count fixture checks four idle frames at both sizes. I inspected the recorded counts and harnesses without running a benchmark.

All four temporary repros ran on macOS with `SHADCN_RS_AGENT=LIST-OUTPUTS-REV cargo test -p gui --features testing --test poc_list_outputs_rev review_ -- --nocapture`. I removed the repro file after collecting the output.

FAIL
