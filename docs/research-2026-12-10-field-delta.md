# FIELD-DELTA: a frames blob that sends every frame of a busy 120 Hz minute

Task FIELD-DELTA (issue 856, D310). Decisions: D328 (the encoding), D329 (the exact column schema). ADR: [ADR-0051](adr/0051-field-data-explains-every-frame.md) §4, §7.

## Goal, invariant, owner, workload

- **Goal (the owner, D310).** gui-telemetry sends the `FrameRecord` and attribution block of every UI frame,
  within 500 KB of logs per active minute (uncompressed JSON, `volume::ACTIVE_MINUTE_BYTES`).
- **Invariants.**
  - The decoder is exact: the same 384-byte records and attribution blocks come out, byte for byte.
  - Each `frames` blob decodes alone. Its delta base starts at zero at the blob's first frame. A window's logs
    are delivered, refused or resent one by one (D322), so the unit of independence is the blob, not the window.
  - The UI thread does no new work. All encoding happens on the gui-telemetry worker.
- **Owner.** gui-telemetry `encode.rs` owns the encoding. `tools/field_profile.py` owns the decoder.
  `tests/support/field_referee.py` keeps its own separate parser.
- **Workload.** The three cases in `crates/gui-telemetry/src/measure.rs` (idle frames, a 10k-row list scrolling
  every frame, App Data refreshed every frame) at 120 Hz: 7,200 frames per minute.

## Why v2 fails

v2 deflates each log's 384-byte records and attribution blocks back to back, then base64-encodes the result.
In a busy frame most of the record repeats the previous one or moves by a small step: the frame number, `t0` on
the vsync grid, the commit, 38 counts that hardly change, and entry keys that are mostly the same as last frame's.
Deflate can only find byte matches, and at most 32 KB back. It cannot see that a field moved by +1, or that a
time moved by a small amount. That leaves about 113 B per App Data frame. At 7,200 frames that is 815 KB a minute
against a 500 KB share, so 40% of the frames were left out (4,173 of 7,200 sent in today's `measure.rs` run).
base64 then charges 33% on top, and the budget counts it, because the budget is uncompressed JSON. The deflated
request body wins that 33% back on the wire, but not against the budget.

## Peers: how each one encodes frame or trace streams, and where it broke

| peer | mechanism | where it breaks | what we take |
|---|---|---|---|
| Perfetto incremental state, as used by Mesa (`references/mesa/src/util/perf/u_perfetto_renderpass.h:33-66`, `:158-190`, `:225-236`) | Packets in a sequence share interned ids and delta state. A reader rebuilds it from earlier packets, and `SEQ_INCREMENTAL_STATE_CLEARED` marks a reset. | When earlier packets are lost (ring wrap, or tracing that started late), later packets cannot be resolved. Every producer must detect `was_cleared` and re-emit its setup packets (`:36-44`). Names that are re-interned later get attached in the wrong order (`:195-200`). | State across units costs recovery machinery. Our unit of loss is one log, so the delta base resets at every blob and nothing needs re-emitting. Names stay as they are: `names` deltas are merged per session and are order-free (§4.4). |
| SurfaceFlinger transaction tracing (`references/android-frameworks-native/services/surfaceflinger/Tracing/TransactionTracing.cpp:314-320`, `:371-404`, `:411-430`) | Each entry holds the layer changes, a delta. When the ring evicts entries, their deltas are folded into a synthesised "starting state" entry, so the remaining ring still decodes. | A delta that names a layer missing from the starting state is dropped with a warning: "Could not find layer id", `:383-390`, b/238781169. Folding has to follow every create and destroy (`:399-403`). | A delta stream that outlives its base needs a rebuilt base, and that rebuild is where it broke. We avoid the problem: one blob is one delta chain, never trimmed. |
| OpenEXR ZIP (`references/bui/kit/extern/openexr/src/lib/OpenEXRCore/internal_zip.c:255-287`, `:367-410`, `:290-325`) | Before zlib it splits bytes into planes and runs a byte-delta predictor. Each chunk of scanlines is independent. If compression does not shrink a chunk, the chunk is stored raw. | The decoder trusts sizes from the file, so it must check that the inflated size equals the declared size and fail with `EXR_ERR_CORRUPT_CHUNK` (`:311-316`). This decode path is where OpenEXR's fuzzing CVEs were. | Transform first, then deflate, with chunks that stand alone. We measured byte planes (below); they did no better than varint columns on our data. The decoder has to validate every count against the bytes actually left. |
| HWUI JankTracker / ProfileData (`references/android-frameworks-base/libs/hwui/ProfileData.cpp:36-80`, `:86-100`; `JankTracker.h:72`, `:100`) | Android never ships every frame. It keeps a 57-bucket lossy histogram plus a ring of the last 120 `FrameInfo`s. | The histogram loses per-frame causes, and merging halves old counts (`>>= divider`). The 120-frame ring only covers the last 2 s. | D310 rejects this trade for us: every frame goes. Android shows the cheap route, and that route loses what ADR-0051 wants. |
| makepad XR sync codec (`references/makepad/xr/src/net/xr_net_protocol.rs:265-340`) | LZ4 per frame, kept raw when it does not shrink. | Each frame is compressed alone, so small frames get little benefit and often go raw. | Compressing frame by frame without cross-frame context is the weak baseline. v2's per-record estimate in `choose` has the same weakness. |
| Gorilla (Pelkonen et al., VLDB 2015, §4.1; not in `references/`) | Timestamps are stored as delta of delta, and floats as XOR with the previous value. | XOR works well for slowly changing floats and badly for noisy integers. Measured on our data: "xor prev block" saves 5–26% against 85–89% for columns. | `t0` is stored as a delta of delta, which is 0 on a steady vsync grid. Everything else is a typed arithmetic delta, not XOR. |
| Tracy (not in `references/`; upstream `TracyProfiler.cpp` writes each zone's time as a delta against a per-thread reference and sends one LZ4 stream per connection) | Delta times inside one long compressed stream. | The stream is decodable only from its start. A capture cannot join a running stream unless the client resends its state (on-demand mode). | Same lesson as Perfetto: a delta base that spans units is unsafe when units are lost one by one. |

`refx search` found no Perfetto or Tracy sources (`references/chromium/third_party/perfetto` is empty). The Mesa
header is the closest in-tree use of Perfetto's interning and incremental state.

## Measured

**Method.** A scratch test (`crates/gui-telemetry/tests/scratch_field_delta.rs`, deleted afterwards) drew
**7,200 distinct frames** per case with the same scenarios as `measure.rs`. Each frame's block came from the
engine's pool. As in `measure.rs`, the frame number and `t0` were rewritten onto the 120 Hz grid. Python
prototypes (also deleted) encoded each 10 s window into self-contained logs. Each log was filled greedily to the
48 KB `FRAMES_LOG_TARGET` and charged 355 B of keys and decoration. The figures below are `frames` log bytes per
active minute (JSON).

**Capture artefact.** `measure.rs` replays 120 captured frames in a cycle. With delta columns, one column's 120-frame
cycle repeats within a few hundred bytes, so deflate matches it. On that replay App Data came out at 9.7 B/frame,
against 62.8 B/frame on distinct frames. `measure.rs` must therefore replay at least one window (1,200 frames) of
distinct frames (task split, step 4).

| candidate (each log self-contained) | idle | scroll 10k | App Data |
|---|---:|---:|---:|
| v2: raw records, zlib 6, base64 (today) | 157,198 | 451,900 | 814,698 |
| XOR with the previous block, zlib, base64 | 115,390 | 469,300 | 774,718 |
| rows: change mask plus zigzag delta varints, zlib, base64 | 33,974 | 289,996 | 516,756 |
| rows: change mask plus raw varints | 56,150 | 281,796 | 561,311 |
| **columns: zigzag delta varints, zlib 6, base64** | 24,166 | 240,845 | 452,032 |
| columns, zlib 9 | 24,102 | 237,926 | 450,364 |
| columns, entries matched by key instead of by slot | 24,166 | 243,613 | 452,032 |
| columns, `max_ns` sent as `self_ns − max_ns` | 24,166 | 236,902 | 456,136 |
| columns: raw varints (no delta) | 43,038 | 242,749 | 501,940 |
| **columns: zigzag delta varints, zlib 6, base85 (chosen)** | 22,795 | 225,165 | 423,835 |

- **Per frame, App Data:** 113.2 B (v2), 62.8 B (columns, base64), 58.9 B (columns, base85).
- **Window logs.** These come on top. The idle calibration against `measure.rs`'s 195,087 B gives about 11–20 KB a
  minute. The 1/32 estimate margin in `close` takes another 16 KB. App Data then needs about 440 KB (base85)
  or 467 KB (base64) of the 496–512 KB share.
- **Run-to-run spread.** The same v2 App Data case sent 4,173 frames today. Issue 856 recorded 4,900–5,130 on
  other runs at the same byte cap, so bytes per frame vary by roughly 15–20% with machine noise: timing bits
  carry most of the entropy. base85 and an exact chooser with no 1/32 margin keep App Data inside the share
  through that spread. base64 alone does not.
- **Where the remaining bytes go (App Data, 1,200 frames, zlib 9 per stream).**

  | stream | B/frame |
  |---|---:|
  | entry `self_ns` | 15.5 |
  | entry `max_ns` | 12.6 |
  | the 7 nonzero UI times | ≈ 14 |
  | entry counts | 0.6 |
  | everything else | < 0.5 |

  Noisy nanosecond times are the floor. Every layout of those columns lands within 10% of the others: byte
  planes, varints, slot-grouped, raw or delta. LZMA does only 7–10% better than zlib 9, so another entropy coder
  would not buy enough to justify a dependency.
- **Lever left (outside this blob).** Quantising the time fields to 42 ns (Apple Silicon's tick) cuts App Data from
  452,032 to 319,948 B (−29%). Quantising to 1 µs cuts it to 180,990 B (−60%). That changes record precision, not
  the blob, so it is filed for the performance-dx-lead and is not part of D328.
- **Field-like sensitivity (synthetic, not gated).** The test filled `shown_ns`, `gpu_ns` and `render_ns` with
  seeded jitter, as a render thread would, and added one memberless present per frame.

  | case | v2 | columns, base64 | columns, base85 |
  |---|---:|---:|---:|
  | idle | 559,408 | 218,042 | 204,555 |
  | scroll | 853,461 | 454,244 | 425,915 |
  | App Data | 1,225,286 | 655,850 | 612,715 |

  Busy App Data with full present data still goes past the share. There, D310's interest order (detector, jank,
  latency, baseline, rest) decides what is sent. The precision lever above is the next step for that case.
  Encoding present times relative to their own `vblank_ns` saved 12% of the present section: 14.8 against 16.8 B
  per present.

**Encode cost on the worker** (Rust, release, `miniz_oxide` level 6, logs of 600 frames, best of 5; machine load
5.5–6 on 10 CPUs):

| case | v2 (zlib + base64) | v3 columns only | v3 + zlib + base64 | v3 + zlib + base85 |
|---|---:|---:|---:|---:|
| idle | 2,253 ns/frame | 412 | 689 | 680 |
| scroll | 5,186 | 535 | 1,419 | 1,690 |
| App Data | 8,314 | 517 | 2,334 | 2,358 |

v3 costs less than v2, because deflate sees 3.5 times fewer bytes. At 120 Hz that is 17 ms of worker CPU per
minute. The UI thread does nothing new: it writes the same blocks into the same pool.

**Exactness.** A Python v3 decoder written separately from the encoder round-tripped all 7,200 frames of each case
byte for byte, in logs of 600 frames. Decoding plus encoding in pure Python costs 57–79 µs per frame, about 0.5 s
per busy minute of session.

## Rejected alternatives

- **One deflate stream or a shared dictionary across a window.** A lost or refused log would break the logs after
  it, the way Perfetto and Tracy break. The gain is also small: the delta restart costs one record per log, about
  150 B against roughly 40 KB.
- **A fixed preset dictionary.** It helps only each log's first record, about 12 logs a minute. The gain is under
  2 KB a minute, so it does not pay for a dictionary versioned in two languages.
- **Bigger logs, up to the 1,000,000 B hard stop.** These save only the 355 B per-log charge. A frames log costs
  about 0.5% of a minute, and 48 KB is a volume choice (FIELD-SPIKE).
- **Byte planes (Blosc/OpenEXR style) instead of varint columns.** Within ±5%, and worse on scroll: 8,267 against
  7,254 B for `self_ns`.
- **Entries matched by key across the whole previous frame.** Same size as matching by slot (scroll 243,613
  against 240,845), with a map per frame on the worker. Slot plus key check is simpler.
- **zstd or LZMA.** About 10% better at best. zstd is a C dependency or an immature pure-Rust encoder, and only
  Python 3.14 ships it in the standard library.
- **Dropping text encoding altogether.** The logs intake takes JSON, and a blob must be a string. Bytes 0x80–0xFF
  cost 2 bytes each in UTF-8, so base85, at 1.25×, is close to the 1.22× floor of the 93 printable,
  JSON-unescaped characters.

## Revisit when

- A live session shows App Data-class minutes above 90% of the share with v3. The next step is then time precision
  (the issue filed with D328), not another blob layout.
- The live intake probe of base85 fails: a character is changed or escaped, or the sha256 does not match. Then
  blobs stay base64, the margin note in ADR-0051 §7 is updated, and the precision issue becomes the requirement.
- Datadog starts metering compressed bytes, or D310 is restated in wire bytes. The request body's deflate then
  takes back the text overhead, and base64 is enough.

## Base85 intake probe

`python3 tools/field_dd.py spike --base85 --timeout 90` sent one synthetic log to
`field-obs-check` (run `00ac9189f60f4c6a885079b8c76c2705`). The deflated request received
HTTP 202. The logs search for that run returned all 1,000,000 characters, covering the
85-character RFC 1924 alphabet. Sent and stored SHA-256 both matched
`d0ba79a24ea6a1a27c4613b992b2a4ac57a266f15a118e632d07344f0b524ac6`.
D328 uses base85 for frames, profiles and incident blobs.

## Task split

- **FIELD-DELTA-B** runs first. It writes the canonical v3 specification in the fixture
  README, implements the Python codec and base85 envelope in `tools/field_profile.py`,
  updates `tools/field.py` self-tests and regenerates fixtures with
  `tools/fixtures/field/make.py`. Its last change gives `field_referee.py` an independent
  v3 parser after the owner transfers the claim from FIELD-SEND-C.
- **FIELD-DELTA-A** implements the Rust sender and tests it against the Python decoder.
  It owns the captured-pool-block test (class 11), class 13 and the measure.rs test
  (class 28).
