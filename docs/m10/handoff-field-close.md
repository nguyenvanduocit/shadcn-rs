# FIELD-CLOSE brief (engine lane, cap 3)

Canonical sources:
- ADR-0051: §2 invariant 4 (gui never sends), §7 (transport, spool, volume D310), §11 class 22 (close never waits on
  the network).
- Issues 849, 884 and 883 in docs/issues.tsv. The issue id is the row number minus 1.
- Decisions D311 and D313 (Feed waker, timed wait), D319 and D320 (gestures).

## Goal

Every real run of an app keeps its last field window. Today `shadcn::run` holds `Telemetry` until `gui::run` calls
`std::process::exit`. That loses:
- the open 10 s window;
- unsent RUM and app events.

Closing must never wait on the network.

## Items

1. Issue 849, the exit path. `gui::run_until_closed` already returns once the window has closed.
   - Make `shadcn::run`/`run_with` (crates/shadcn/src/run.rs) use it. Then close telemetry, then exit the process
     with the same code `gui::run` would have used.
   - Prefer that path over a new hook in gui. If gui needs a change, keep it minimal; a public API change goes to
     the architect.
   - Apps that call `gui::run` directly with `Telemetry::attach` should not silently lose data either. Document the
     right pattern in the gui-telemetry README, or give them the same path.
2. Issue 884 (class 22). `Telemetry::drop` and the new close must not wait on an in-flight POST.
   - Signal stop, then join with a bounded deadline (pick it and write it down, for example 200 ms).
   - Whatever was not sent stays in the spool for the next start: the closing window, pending RUM and app events.
   - Keep the conservation counters honest.
   - Repro to add red-first: Codex's `close_does_not_wait_for_a_network_ack`. The intake holds the POST, and `drop`
     must return within the deadline while the intake has still not acknowledged it. Then the next start must send
     the spooled data exactly once.
3. Issue 883. A compositor-only scroll gesture's completed `InputSeen` (observe.rs `Watch::scrolled`) has an empty
   component path. Name the scroller: the compositor knows which scroll node it moved. Keep zero allocation on the
   render thread. Make the RUM scroll action's `action.target.name` carry it.

## Paths

- crates/shadcn/src/run.rs. It has an older uncommitted doc-comment diff from another agent about
  SHARED_CLIENT_TOKEN: keep those lines exactly as they are.
- crates/gui-telemetry/src/ (lib.rs, worker.rs, window.rs, spool.rs, rum.rs), crates/gui-telemetry/tests/, and
  crates/gui-telemetry/README.md.
- crates/gui/src/app.rs, crates/gui/src/observe.rs, crates/gui/src/compositor/ (883 only), and docs/api/gui.txt.

## Not yours

- crates/gui/src/mailbox.rs, refx.toml and docs/m10/measures.tsv: another agent's diffs.
- tools/: FIELD-TOOL-B works there in parallel.

## Rules

AGENTS.md engine lane:
- Write the failure-class tests red first. Class 22 is the main one; also check 5 (disposal) and 13 if touched.
- Prove each fix with a targeted revert of your own lines.
- Run filtered tests only, never a suite. Use `SHADCN_RS_AGENT=FIELD-CLOSE` on every cargo call.
- Edit with Edit/Write only. Never read `.env` or print a token. Tests use only the localhost intake stub.
- Finish with `tools/check.sh <your paths>`.

Report at the end of this file, per item:
- what changed;
- the test name, and whether it fails without the fix;
- the files touched;
- the commands you ran;
- anything left over.

## Transport decision requested

ADR-0051 §7 retries a group until the client sees a 2xx. If the intake accepts a POST and its ACK is lost at process exit, retrying can duplicate the accepted group. The existing HTTP transport uses a fresh request ID for every POST and specifies no intake-side deduplication contract. May FIELD-CLOSE retain the ADR's at-least-once delivery and prove exactly one acceptance in the held-POST test by having the first intake leave that POST unaccepted?

Owner confirmed at-least-once delivery, with one acceptance when the first intake never accepts the POST. The README records the duplicate case.

**Worker ownership.** D311 has one worker both drain the feed and make synchronous HTTP calls. While that worker is inside a POST it cannot persist the final window before process exit. May we keep one feed/spool owner and give blocking HTTP to a second, parked transport thread? I propose a single 100 ms ACK budget starting at drop, after which the spool owner abandons its wait. Local queue drain and disk writes must finish before process exit, so disk latency is outside the network budget.

The architect approved D322. The owner collects throughout an in-flight POST and waits up to 100 ms for answers after staging the final data.

**Retired scroll target.** The render thread can carry the generation-checked layout slot at zero allocation. The UI resolves the slot on gesture delivery. This names a live scroller, and cannot misattribute to a replacement, but if the scroller unmounted before delivery, the old path is gone. Is an empty target for a retired slot acceptable for 883, or should the commit producer retain historical paths? The latter changes where and how long we retain component names for observed windows.

The owner requested the profile site ID at gesture begin. The producer at `crates/gui/src/paint.rs:2295` has `node.charged.site` while constructing the compositor's scroll node. Carrying it costs one u32 and no lookup on the render thread. To use the existing names delta across crates, please extend the path claim to that producer and approve an additive `ScrollGesture::scroller_site: u32` (0 for unknown). The telemetry worker can resolve the site's name segments and count an unknown target. A live slot can still supply named element paths to observers.

D323 approved the field and the producer edit.

## Engineer report

| Item | Implementation and evidence |
|---|---|
| 849, process exit | `shadcn::run_with` calls `gui::run_until_closed`, drops telemetry and exits with 0 or prints the window error and exits with 1. `run` delegates to it. The direct-gui README and crate example use the returning runner. The child-process test `window_exit_persists_the_final_event_and_preserves_status` failed at exit 0 when the telemetry drop was removed. It exercises the post-window exit handler for both results. |
| 884, class 22 and disposal | D322 keeps feed collection, the final window, the spool, claims and counters on one owner. The POST thread receives bytes and a group ID. Only the owner applies the matching answer. The 100 ms total answer budget starts after local staging. A lost ACK can produce a duplicate on replay. The localhost `close_does_not_wait_for_a_network_ack` took 18.89 s on the old worker and failed its 200 ms wall-time assertion. Its restart referee checks one accepted session, window, last app event and final RUM view from the original run. |
| 884, frame collection and conservation | `a_held_post_leaves_the_frame_pool_draining` failed on the old worker because fewer than 96 frames survived. The fixed worker records at least 96 frames, zero pool drops. The conservation generator varies when transport answers are applied. The group-prefix regression accounts for separate session and events POSTs under D322. File claims remain held through acknowledgement, including partial rewrites. |
| 883, identity and late delivery | The scroller producer copies the existing profile site. The compositor copies it on first movement and the UI can resolve the generation-checked live slot. RUM resolves the site through the feed's name deltas, including after the feed closes. Unnamed scroll actions increment `dropped.scroll_targets`. The original RUM test received an empty name before the fix. `retired_scroller_keeps_its_gesture_target` removed the actual scroller mid-gesture and failed with slot-only resolution. The fixed action ends in `ResultsList`. The seeded present test checks the first moved scroller across mixed routes until close. |

### Local references

Chromium verifies the latched node's identity against an independent expected element ID in `references/chromium/cc/trees/layer_tree_host_unittest_scroll.cc:1201`. WebKit carries the scrolling node ID in asynchronous scroll notifications at `references/webkit/Source/WebKit/UIProcess/RemoteLayerTree/mac/RemoteScrollingTreeMac.mm:227`. Rerun records its disconnected-flush shutdown race and timeout fix in `references/rerun/CHANGELOG.md:6620`. Here the ID also needs a name after disposal, and a timeout alone cannot drain the frame pool during a POST. D323's session-stable site and D322's local owner cover those cases.

### Scope and verification

Changed files are `crates/shadcn/src/run.rs`, telemetry's README, `src/{lib,worker,rum,spool,window}.rs`, `src/worker/conserve.rs`, `tests/{delivery,intake,send}.rs`, GUI's `src/{app,observe,paint}.rs`, `src/compositor/{latch,mod,present,tests}.rs`, `src/compositor/present/tests.rs`, `docs/api/gui.txt` and this brief. The producer edit in paint is one field copy. The pre-existing shared-token documentation edit in shadcn is preserved.

Cargo invocations used `SHADCN_RS_AGENT=FIELD-CLOSE CARGO_NET_OFFLINE=true` on macOS. Tests used local intakes. The targeted commands used `cargo test -p <crate> --lib <test>` for unit tests and `cargo test -p gui-telemetry --test <file> <test>` for integration tests. Scenario reruns set `GUI_COLD_CHECK=1`. No commit.

| Cargo filter target | Test filters run individually |
|---|---|
| `shadcn --lib` | `window_exit_persists_the_final_event_and_preserves_status` |
| `gui --lib` | `seeded_gesture_keeps_the_first_moved_scroller_until_close` |
| `gui-telemetry --test send` | `field_send_b_scrolls_are_one_action_per_gesture`, `retired_scroller_keeps_its_gesture_target` |
| `gui-telemetry --test intake` | `close_does_not_wait_for_a_network_ack`, `a_held_post_leaves_the_frame_pool_draining`, `a_server_error_is_retried_until_the_intake_takes_it`, `an_app_that_exits_mid_send_sends_its_logs_next_run` |
| `gui-telemetry --test delivery` | `field_send_b_live_workers_claim_groups_before_posting`, `a_batch_prefix_is_not_accepted_twice` |
| `gui-telemetry --lib` | `field_send_b_claim_is_recovered_after_process_exit`, `every_frame_and_drop_count_arrives_exactly_once`, `a_batch_is_capped_by_bytes_and_by_logs`, `a_refused_window_gives_back_its_counts` |

One macOS rerun exposed a timeout overshoot: staging took 6.6 ms, then a single 100 ms `recv_timeout` returned at 252 ms elapsed. Close now rechecks its monotonic deadline between parks of at most 5 ms. Normal operation has no polling timer. The retired-scroller test also injects an unknown site and verifies exactly one unattributed target across the window and carry counters. The shadcn exit-status test uses child processes with both window results; the gesture tests use the real offscreen compositor. A native window-close interaction was not exercised.

Targeted mutations were removed after running the repros. Using the HTTP timeout for the owner's final wait made the held-POST test fail at 5.017 s. Zeroing only the producer's site copy made the retired-scroller test fail on its captured ID. Restoring each fix made its repro pass. The exit-handler drop mutation and its failing subprocess are recorded under 849 above.

Final verification: the scoped `SHADCN_RS_AGENT=FIELD-CLOSE GUI_TELEMETRY=off tools/check.sh <files listed above>` passed, exit 0. The API snapshot and Clippy passed. The filtered tests listed above passed, including cold runs for both RUM gesture scenarios, the seeded gesture test, held-POST close and held-POST pool drainage. Independent engine-lane review and ledger closure remain with coordination.

Native check question: `run_with` exclusively owns the telemetry handle and the only app-event API is `Telemetry::event(&self, ...)`. May the testing build of gui-telemetry offer a per-config way to queue one named event at startup on that same session? This keeps the native check on the real public runner. A second Telemetry would have a different session and lifetime.

### Native macOS close check (D290)

The owner moved custom app-event access to a separate product question. The live check uses the public `shadcn::run_with` unchanged. It posts AppKit mouse events through the resize example's existing driver, clicks the content, waits for the app to repaint and clicks the native title-bar close button. The parent measures from immediately before sending the close command through observing process exit. Its localhost intake holds the complete first POST without answering. Each run starts with a fresh field folder beside the executable in the agent's target directory.

The parent verified the session log, closing window, matching frame records, final inactive RUM view and content click in that session's spool. The inactive view is the close evidence for RUM; the session log itself records startup. Files for the check are `crates/shadcn/examples/live_close_check.rs`, `crates/shadcn/Cargo.toml` and `Cargo.lock`.

Command on this Mac: `SHADCN_RS_AGENT=FIELD-CLOSE CARGO_NET_OFFLINE=true cargo run --locked -p shadcn --example live_close_check` (exit 0).

```text
PASS native close to exit 0 in 171.5ms (300 ms bound, POST unacknowledged)
PASS closing window and 3 frame records, final inactive view and CloseProbe click in the same session
```

## Round 2

| Review item | Change | Regression and targeted revert |
|---|---|---|
| 1. Interrupted close loses carry | Startup leaves counts on disk. Under the install's carry lock, a complete window atomically replaces the counts, then moves to its sendable filename. Restart finishes an interrupted rename. Eviction or permanent rejection of a persisted window transfers its counts back through a recoverable local ledger before releasing the file claim. Close checkpoints remaining counters before waiting. | `carry_survives_interrupted_close` killed the real child after its final app event reached disk. The original and the restored startup unlink both left 0 of 7. The fix preserved 7. `interrupted_close_conserves_every_carried_count` kills a subprocess at 12 boundaries, including window publication, event staging, the held answer, and both sides of a permanent refusal. The restart referee sums carry and spooled windows. |
| 2. A glide-stop touch fixes the wrong site | The route supplies whether the wheel delta can actually move the target at its stamped position. The first moving scroller fixes the gesture's site. | `touching_an_inner_glide_then_moving_horizontally_names_the_outer_scroller` starts an inner glide, touches it and swipes horizontally. Restoring first-compositor-event selection returned site 4 (inner) for site 3 (outer). |
| 3. Close starts a POST | The owner stages the tail locally. Only the outstanding POST can receive an answer during close, including after a partial acknowledgement. | With the 150 ms localhost intake, `a_slow_intake_accepts_the_closing_group_once_after_restart` saw 2 copies of the event before the fix and when close submission was restored. The fixed run accepted the original session and final event once each. An ACK lost on a POST already in flight still permits a duplicate. |
| 4. Edge gesture has no target | Until something moves, the latest known latched scroller supplies the site. RUM counts an unknown target when both its site and its resolved path are absent. | Restoring the old selector made `a_stationary_gesture_at_the_edge_names_its_latched_scroller` return no slot. The seeded gesture referee covers moving, zero-delta and edge events. The retired-scroller RUM test also covers a known site without a name delta and a genuinely unknown site. Counting both yielded 2 drops for 1 unknown target. |
| 5. Fixtures rely on a 100 ms delivery deadline | Tests that inspect the wire wait for acknowledgement during normal collection or replay the files left at close. The clean conservation run drains before stopping. The subprocess generator separately exercises interrupted delivery. | Removing the clean drain failed all 24 conservation seeds. Removing replay from `every_observed_page_visit_gets_a_view_or_a_drop_count` yielded 0 of 2,000 views. The sender-to-investigator fixture now sets page labels inside the window turn and reads v2 present membership. The password assertion checks textual fields where typed content could appear. |
| 6. Old RUM applications leave unsendable groups | Startup claims old RUM files and durably counts each discarded event if the configured application changed or RUM was disabled. | `startup_counts_rum_for_a_replaced_or_disabled_application` left the old group on disk when startup retirement was removed. The fixed cases each retire the group and persist two RUM drops. |
| 7. README frames replay key | The README includes both blob and names digests in the ADR-0051 §7 key. | Restoring the old README failed the key assertion in `spilled_names_survive_ingestion`. With the corrected key the investigator recovered all 600 page names. |

The filtered cargo runs used `SHADCN_RS_AGENT=FIELD-CLOSE CARGO_NET_OFFLINE=true` on macOS with localhost intakes. Round 2 edits are in telemetry's README, `src/{spool,worker,rum}.rs`, `src/worker/conserve.rs`, `tests/{delivery,intake,send}.rs`, `tests/support/mod.rs`, GUI's `src/compositor/{latch,mod,present,tests}.rs`, `src/compositor/present/tests.rs` and this report.

The gesture generator's seed 7 also caught a moving scroller with an unknown identity inheriting a previously known slot. The first moving event now fixes the identity even when unknown. The 64-seed run passed. Both the cross-process claim recovery and the simultaneous live-worker claim tests passed, along with the contended daily-cap check and partial-group replay.

Native rerun with `cargo run --locked -p shadcn --example live_close_check`, exit 0.

```text
PASS native close to exit 0 in 152.7ms (300 ms bound, POST unacknowledged)
PASS closing window and 3 frame records, final inactive view and CloseProbe click in the same session
```

Final verification passed with exit 0 using `SHADCN_RS_AGENT=FIELD-CLOSE GUI_TELEMETRY=off CARGO_NET_OFFLINE=true tools/check.sh` and the explicit FIELD-CLOSE paths listed above and in the round 1 scope. The targeted gesture, retired-scroller RUM, sender-to-investigator and open-window stop scenarios also passed with `GUI_COLD_CHECK=1`. All temporary mutations were removed. Changes are uncommitted.
