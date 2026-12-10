# FIELD-DELTA (+ FIELD-DELTA-B) r1 review brief

You are an independent code reviewer. The repo is /Users/firegroup/projects/shadcn-rs, a Rust GPU GUI library;
`gui-telemetry` sends field data, and the Python tools in tools/ decode it. You review its uncommitted working
tree.

READ-ONLY, with one exception: ONE repro file, `crates/gui-telemetry/tests/repro_<tag>.rs` or
`tools/fixtures/field/repro_<tag>.py`, which you delete when you finish.
- Prefix every cargo command with SHADCN_RS_AGENT=REVIEW-DELTA-<tag>.
- Do not set CARGO_TARGET_DIR, use /tmp, run cargo clean or change git state.
- Never send to Datadog.

EVIDENCE: an IMPORTANT finding needs the code path (file:line), the full repro, and its run output. Without
those, it is PLAUSIBLE at most.

SCOPE: D328 and D329 (docs/decisions.tsv; ADR-0051 §4 and §7; docs/research-2026-12-10-field-delta.md).
Frames blob v3:
- per-blob self-contained column deltas;
- attribution entries keyed against the same position in the previous frame;
- present columns;
- zlib then base85;
- exact JSON-size chooser;
- telemetry_version 3.

Invariants:
- the decoder is exact (byte-for-byte records);
- every blob decodes alone;
- the D310 budget is met with every frame on the three measure.rs workloads;
- no UI-thread allocation;
- bounded worker buffers;
- the decoder rejects malformed input.

The scope does NOT include the time-precision follow-up (parked) or anything in D326 and D327.

Review round 1, the only round with a hunt (the owner wants telemetry wrapped up, D330): rank IMPORTANT only for
a real bug inside that scope. Everything else is a NIT or OUT-OF-SCOPE, one line each. The verdict is PASS when
there are no IMPORTANT findings.

Claims and measurements: docs/m10/handoff-field-delta-b.md (the Round 1 report and the FIELD-DELTA report).
Changed files: crates/gui-telemetry/src/{encode.rs, window.rs, incidents.rs, measure.rs, worker.rs},
crates/gui-telemetry/tests, crates/gui-telemetry/README.md, tools/field_profile.py, tools/field.py,
tools/field_dd.py, tools/fixtures/field/ and crates/gui-telemetry/tests/support/field_referee.py.

Look for:
- Encoder/decoder disagreement on edge values:
  - u64 wrap in the deltas (times, frame numbers), the frame-number delta minus 1 at a gap or a repeat, and the
    t0 delta-of-delta;
  - entry counts 0 and 256, a key change at the same position, folded `<other>` rows;
  - presents with shown_ns of 0, and input members.
- Whether field_referee.py really is independent of field_profile.py (class 11), and whether the deliberately
  broken encoders are real.
- The chooser: exact size, at most 3 encodes, never over the per-log ceiling, D310 priority kept.
- Decoder hardening: truncation, oversized counts, varints over 10 bytes, trailing bytes.
- The measure: are the 1,200+ frames really distinct (no cycle that deflate exploits)? Is "every frame sent"
  asserted?
- Allocation on the UI thread, and the worker's buffer bounds.

Filtered runs only, for example:
- `cargo test -p gui-telemetry --lib encode`
- `cargo test -p gui-telemetry --test <the new test>`
- `python3 tools/field.py selftest-obs`

Final answer: PASS or FAIL, then the findings. Confirm your repro file is deleted. Be concise.
