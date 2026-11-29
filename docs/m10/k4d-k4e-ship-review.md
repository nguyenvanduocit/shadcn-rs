# K4d r5 and K4e r4 independent ship review

**Joint ship verdict: FAIL. Scoped regression verdict: PASS for both K4d r5 findings and both K4e r4 identity defects.** A focused rerun reproduced the known K4g mailbox replay failure in the integrated checkout.

## K4d r5

- **Never-placed layer cleanup fixed.** The permanent test in [k4d_presence.rs](../../crates/gui/tests/k4d_presence.rs#L629) covers the original shape, with a control nested in an ordinary div inside deferred content under a hidden declarer. It observes one mount, one cleanup in the removal frame, and still one cleanup after the deadline. [Layout patching](../../crates/gui/src/layout/patch.rs#L435) scans changed unbuilt declarations for nested exit stamps, including deferred children, without building layout nodes. [Placement reporting](../../crates/gui/src/layout/write.rs#L109) checks the whole nominated owner's retained root set after placement. The mixed-root and different-owner cases passed.
- **Quadratic lookup paths fixed.** [Hidden owner selection](../../crates/gui/src/component/control.rs#L1831) uses hash membership, and [exit deadline updates](../../crates/gui/src/component/control.rs#L1019) look up the exit directly by row ID. The regression observed exactly 128 and 512 membership lookups for 64 and 256 rows, with every row cleaned up in reverse order in the removal frame. The implementation and counter verify removal of the two reported scans. I did not rerun the 32k wall-time comparison. [Regression](../../crates/gui/src/component/presence/k4d.rs#L41)

## K4e r4 / D046

- **Window root key change fixed.** The root path derives from the current segment, and renewal uses the same segment-and-evidence match as other homes. Changing the key and switching back each produce fresh IDs for the root and its descendants. [Root path](../../crates/gui/src/layout/write.rs#L205) · [Renewal](../../crates/gui/src/layout/patch.rs#L105) · [Regression](../../crates/gui/src/layout/tests/peer.rs#L857)
- **Identity under an unplaced layer fixed.** A previously placed layer is reconciled quietly while its declarer is hidden. Removing and redeclaring its keyed child during that interval produces a new ID on reveal. [Held-layer reconciliation](../../crates/gui/src/layout/patch.rs#L408) · [Regression](../../crates/gui/src/layout/tests/peer.rs#L875)
- The referee rejects an unpaired frame node. The fault tests exercise ignored root segments, skipped held-layer reconciliation and a misplaced segment. The cold peer suite also passed hidden motion, exit rearming on reveal, and the 10-versus-1,000-node allocation check. [Referee](../../crates/gui/src/layout/referee.rs#L297) · [Peer tests](../../crates/gui/src/layout/tests/peer.rs#L677)

## Focused verification on the integrated checkout

| Command | Result |
| --- | --- |
| `cargo test --locked -p gui --test k4d_presence` | 18 passed |
| `GUI_COLD_CHECK=1 cargo test --locked -p gui --test k4d_presence` | 18 passed |
| `GUI_COLD_CHECK=1 cargo test --locked -p gui --lib component::presence::` | 15 passed, including the hidden-list counter and presence failure-class tests |
| `GUI_COLD_CHECK=1 cargo test --locked -p gui --lib exit_visibility_queries_only_nominated_roots` | 1 passed |
| `GUI_COLD_CHECK=1 cargo test --locked -p gui --lib layout::tests::peer::` | 24 passed |
| `GUI_COLD_CHECK=1 cargo test --locked -p gui --lib the_referee_sees_` | 6 passed |
| `GUI_COLD_CHECK=1 cargo test --locked -p gui --lib seeded_structural_edits_keep_every_declared_nodes_id` | 1 passed, default 24 seeds |
| `GUI_COLD_CHECK=1 cargo test --locked -p gui --lib seeded_edits_find_` | 2 passed, both fault variants detected |
| `cargo test --locked -p gui --test component_lints --test process_state` | 18 and 15 passed |
| `cargo test --locked -p gui --test cell_fields` | 2 passed |
| `cargo test --locked -p gui --lib a_sender_dropped_with_nothing_sent_logs_no_mail_and_replays_alike` | 1 failed, replay recorded a click and live recorded none |

The focused probes cover panic recovery, re-entry, disposal and cleanup order, nesting and identity, changes after mount, hide/reveal, oracle independence, cold/live isolation, work growth, and owner isolation. I used the permanent regression tests in the working tree and read the original red output. I ran no workspace suite, made no production edits, and staged nothing.

## Joint checkpoint

- **Known K4g prerequisite failure reproduced.** The [existing repro](../../crates/gui/src/compositor/replay.rs#L2477) sends input once the live page makes its mailbox, while replay settles a frame before replaying the log. The failing log showed `obs seen none`, a press at 7.464500 ms, and the first `obs drawn` entry at 23.082000 ms. The assertion at [replay.rs](../../crates/gui/src/compositor/replay.rs#L2540) reported `left: ["click at (0.0, 0.0)"]` and `right: []` for replay and live respectively. The engineer's resumed workspace runs reported this test passing, which is consistent with the first-frame race already filed against K4g. The zero-mail and bounded-wait assertions passed before the callback comparison failed. [Existing issue](../issues.tsv#L51)
- **The manifest omits ADR source documents.** ADR-0036 names [the K4d gate design](arch-k4d-one-gate.md). ADR-0026 names [the K4e peer shape](arch-k4e-peer-shape.md) and [identity research](arch-k4e-identity.md). Include these three currently untracked files with the ADRs. If the checkpoint carries the decision rows, include [the D046 design](arch-k4e-r3-holes.md) and [the D058 design](arch-k4d-r4-mixed-visibility.md), whose paths those rows cite. The manifest covers the changed GUI sources and tests, including the K4g prerequisites it names. [Checkpoint manifest](runs/K4d/r5-checkpoint.md)
- D045's full quiet-machine benchmark comparison remains open in the available handoff. Workspace verification remains with the engineer. [D045](../decisions.tsv#L46) · [Previous verification report](runs/K4d/r4-report.json)

## K4g replay follow-up

A presented startup frame can have commit 0 and an empty hit table. The test now waits for a presented UI commit before sending the pointer move, keeps the sender drop between the move and press, and checks that live registered the click before comparing the replay. The focused replay test passed both plain and with `GUI_COLD_CHECK=1` after the change. The workspace and D045 evidence remain separate requirements for the joint checkpoint.
