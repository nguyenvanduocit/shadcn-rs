# FIELD-DELTA-B

## Round 1 report

The live intake probe returned HTTP 202 and the logs API returned all 1,000,000
characters with matching SHA-256. Frames, profiles and incident blobs use
zlib level 6 and unpadded RFC 1924 base85. The research note records the run ID
and digest. The canonical wire specification is in the fixture README.

| Test | Fails without the fix? | Evidence |
|---|---|---|
| `spike --base85` | Yes | The previous CLI lacked the probe. One live send and scoped pull passed. |
| `v3 seeded byte round trip` | Yes | The v2 codec lacked the packed-byte path. A v3 decoder without the previous `t0_ns` delta failed the byte referee. |
| `v3 rejects a truncated blob` | Yes | v2 failed the v3 check. A v3 reader that treated the end of an unfinished varint as its terminator failed the check. |
| `v3 rejects counts beyond bytes left` | Yes | v2 failed the v3 check. Removing the v3 count bounds failed the check. |
| `v3 rejects varints over ten bytes` | Yes | v2 failed the v3 check. Removing the u64 overflow check let the oversized v3 varint through to the next stage and failed the check. |
| `v3 rejects trailing bytes` | Yes | v2 failed the v3 check. A v3 reader that ignored the final offset accepted the extra byte. |
| `v3 class 41 clears reused positions` | Yes | v2 rejected the specimen. A v3 writer that kept the previous nonempty entry set through an empty frame failed the wire check. |
| `v3 class 9 changes key at the same position` | Yes | v2 rejected the specimen. A v3 writer that ignored the site when matching an entry failed the wire check. |
| `v3 class 42 gives the same frames the same blob text` | Yes | The v2 blob text differed from the independent v3 vector. Alternating compression levels failed the determinism check. |
| `v3 rejects a same-key flag without a preceding slot` and `v3 rejects an undefined same-key flag` | Yes | Both failed against v2 before the v3 flag reader was added. |
| `field_referee.py --self-test` | Yes | The red test lacked a v3 parser. The independent parser rebuilt two standalone blobs and the detector-frame assertion rejected a second blob encoded against the first blob's last frame. |

`tools/field.py selftest-obs` passed 146/146 and `tools/field_dd.py --self-test`
passed. The independent referee's frame projection agreed on 44 fixture
blobs, and its pprof projection agreed on both fixture sessions. The
Rust sender still emits v2, so the Rust investigator integration awaits the
encoder's v3 captures.

The scoped `tools/check.sh` workspace check compiled and the scoreboard
reported no ratchet regressions. The command exited 1 because all-target
Clippy picked up the two untracked FIELD-PRECISION scratch targets,
`examples/scratch_presents.rs` and `tests/scratch_precision.rs`. The targeted
`gui-telemetry` library and investigator Clippy check passed. The guard
recorded the scratch-target failure in `docs/issues.tsv` for FIELD-PRECISION.

Files touched

- `tools/field_dd.py`
- `tools/field_profile.py`
- `tools/field.py`
- `tools/fixtures/field/README.md`
- `tools/fixtures/field/make.py`
- `tools/fixtures/field/a-logs.json`
- `tools/fixtures/field/b-logs-api.jsonl`
- `crates/gui-telemetry/tests/support/field_referee.py`
- `docs/research-2026-12-10-field-delta.md`
- `docs/m10/handoff-field-delta-b.md`

## D330 checkpoint

The Python codec, independent referee, self-test and regenerated fixtures are
complete in the shared checkout. The referee self-test passed again and
`selftest-obs` passed 146/146, including the fixture regeneration check.
FIELD-DELTA-B and FIELD-DELTA share one review after the Rust encoder is
complete. The Rust work awaits the owner's next instruction after FIELD-SEND-C
commits and releases `window.rs` and `worker.rs`.

## FIELD-DELTA report

FIELD-SEND-C committed at `5df54376`. The Rust worker now sends v3 frames and
incident blobs, uses base85 for all compressed blobs, and advertises
`telemetry_version: 3`. It reuses the wire, key and cost buffers. The chooser
keeps D310 interest order, sorts each log's frames by `t0_ns`, and admits a
candidate by its decorated JSON size after at most three encodes. The 1/32
margin is gone. The UI thread and its pool allocation path are untouched.

### Release workload

Each case captured at least 1,200 distinct real pool blocks and replayed
7,200 frames at 120 Hz. Bytes are the decorated, uncompressed JSON for the
minute, including window and incident logs. Encode time covers the frames
blob through zlib and text encoding, best of five passes in 600-frame chunks.
The 10-CPU macOS host's one-minute load was 5.12 before v2 and 5.36 before v3.

| Workload | v2 bytes/min | v2 frames sent | v2 ns/frame | v3 bytes/min | v3 frames sent | v3 ns/frame |
|---|---:|---:|---:|---:|---:|---:|
| Idle | 181,983 | 7,200 | 2,172 | 34,500 | 7,200 | 454 |
| Scroll 10k | 452,457 | 7,200 | 4,645 | 231,338 | 7,200 | 1,460 |
| App Data | 494,925 | 4,157 | 8,332 | 449,326 | 7,200 | 3,529 |

App Data left 3,043 frames unsent in the v2 red run. In v3 all three cases sent
every frame under the 512,000-byte cap.

### Red and green evidence

| Class | Test | Red evidence and v3 result |
|---|---|---|
| 11 | `field_delta_pool_blobs_decode_alone` | v2 had no readable v3 envelope. The independent Python referee rebuilt real blocks passed through `Windows` byte for byte, in permuted log order and also with a log omitted. The replay assigns frame identities and times before forwarding the captured blocks. |
| 11 | `field_delta_referee_catches_a_base_carried_between_blobs_class_11` | The Rust mutation carries the previous block across blob boundaries. The referee accepts the first blob and rejects the second when its record version cannot be rebuilt. |
| 9 | `field_delta_checks_entry_keys_class_9` | v2 failed the v3 envelope check. The broken Rust encoder matches by position alone. The referee rebuilds the wrong second row and the byte comparison detects the mismatch. |
| 41 | `field_delta_clears_reused_entries_class_41` | v2 failed the v3 envelope check. v3 preserves the empty intermediate frame and rebuilds the returning slot from zero. |
| 13 | `field_delta_reuses_buffers_class_13` | v2 failed the v3 framing check and constructed a fresh buffer per encode. v3 retains the same addresses and capacities for all six buffers through 100 warmed encodes. |
| 28 | `a_busy_120_hz_minute_stays_within_the_cap` | v2 failed on 4,157 of 7,200 sent for App Data. v3 passed all three cases. |
| 42 | `field_delta_same_frames_same_blob_class_42` | v2 was deterministic but its text failed the canonical v3 reader. v3's text is byte-identical after encoding an unrelated blob through the same scratch and preserves nonzero reserved and pad bytes. |

The filtered release run passed 12 tests. The local intake, exact present
membership and field investigator integration tests passed normally and
with `GUI_COLD_CHECK=1`. The Python investigator passed 146/146,
including fixture consistency, and both Python self-tests passed.
The two Python decoders agreed byte for byte on 56 frame and incident
fixture blobs. The real-pool replay also passed with `GUI_COLD_CHECK=1`.
The final scoped `tools/check.sh` passed. The scoreboard still reports the
shared engine-debt warning. No commit was made.

## Round 2

Final-window name spills now reserve the decorated frames envelope and name
keys before taking names. Any spill measured over the ceiling stays unqueued.

`field_delta_final_name_spills_fit_the_log_ceiling` reproduced the 49,462-byte
spill against the 49,152-byte ceiling. The fix brought the largest spill to
49,122 bytes and delivered all 600 page names. A targeted revert reproduced
the 49,462-byte failure, and the reapplied fix passed normally and with
`GUI_COLD_CHECK=1`.

All seven filtered `field_delta_` unit tests, all 146 `selftest-obs` checks,
and scoped `tools/check.sh` passed. No commit was made.
