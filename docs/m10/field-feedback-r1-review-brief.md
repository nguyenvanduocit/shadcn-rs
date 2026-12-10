# FIELD-FEEDBACK r1 review brief

You are an independent code reviewer. The repo is /Users/firegroup/projects/shadcn-rs, a Rust GPU GUI library
(crates gui ← primitives ← shadcn; gui-telemetry sends field data). You review its uncommitted working tree.

STRICTLY READ-ONLY, with one exception for a repro test (below).
- Do not edit any other file or change git state.
- Do not run cargo clean, and do not set CARGO_TARGET_DIR or use /tmp.
- Prefix every cargo command with SHADCN_RS_AGENT=REVIEW-FEEDBACK-<your tag>.
- Disk is tight, so build only what you need.
- Other agents may edit crates/gui/src/mailbox.rs, refx.toml and docs/m10/measures.tsv. Those are not this
  round's. If the build breaks briefly, wait and retry.

EVIDENCE. No finding may rest on reasoning alone. Every IMPORTANT finding must carry:
1. The code path: file:line for each step of the state transition or ordering that breaks the invariant.
2. A repro test, given in full as a code block, with its inputs, the expected result and the actual result.
3. A run of that repro, with the observed output pasted. You may create ONE file,
   `crates/<crate>/tests/repro_<your-tag>.rs`, as an integration test using the public API. Run only that
   target, paste the output, and DELETE the file before you finish. If the scenario needs crate-private API,
   give the repro as a unit test, name its module, and mark it "repro not run: needs private API".

A finding without a run repro is at most PLAUSIBLE. A performance finding needs a measured number.

SCOPE: decision D325 (docs/decisions.tsv; ADR-0051 §3.7 D325 bullet), issue 892. The render-side counts
(encoded, uploaded_bytes, atlas_bytes, damage_px, damage_rects, layers, layers_kept) have one owner, the
compositor draw.
- They travel in `Shows::drawn` and are joined into a frame only when present.commit == frame.commit.
- A superseded or never-shown commit, a renewal, an unchanged present and a compositor-only draw charge nothing.
- steady-redraw judges UI work only.
- waste's upload clause runs in the join pass.
- No allocation on the render or UI thread.
- The wire layout is unchanged.

Rank a finding IMPORTANT only if it is a real bug or a real performance or allocation problem inside that
scope. Report problems outside the scope as OUT-OF-SCOPE, one line each. Minor issues are NIT. The verdict is
PASS when there are no IMPORTANT findings.

USER CODE (AGENTS.md "Threat model for user code"): app code that is wrong in ordinary ways is in scope; app code
built to defeat the engine is not. Bridge-only defects (legacy path) are OUT-OF-SCOPE "bridge, K8".

CLASS: tag each finding systemic, architectural, long-term or minor. For systemic and architectural findings,
name the root cause in one line. A sub-visible numeric difference is a NIT unless it drifts, breaks determinism
or flips a discrete outcome.

Review FIELD-FEEDBACK round 1 (first review). The claims and changed files are in
docs/m10/handoff-field-feedback.md, section "Round 1 report". The research note is
docs/research-2026-12-10-field-feedback.md. Changed files (`git status`):
- crates/gui/src/{app.rs, profile.rs, scene.rs}
- crates/gui/src/compositor/{present.rs, present/tests.rs, thread.rs}
- crates/gui/src/gpu/{atlas.rs, mod.rs, tests.rs}
- crates/gui/src/profile/{detect.rs, record.rs, tests.rs, wire.rs, wire/detectors.rs, wire/tests.rs}
- crates/gui-telemetry/src/{encode.rs, window.rs, worker/join.rs}
- docs/api/gui.txt

Look for:
- Failure classes in docs/failure-classes.md that this change touches: 20 (silence), 39 (stamp on another
  clock's epoch), 40 (charged where paid, not caused) and 41 (a bounded side table spilling over). Also
  check the present/ledger ordering classes. Say which classes you probed.
- Join ordering: a present drained before its UI record; a UI record arriving after its present was retained
  or evicted; a commit drawn twice, as a draw and then a renewal; a failed or skipped draw (no submit, surface
  lost, resize) that still carries counts; counts lost when the worker's retained-present table is full or the
  window rolls over between record and present.
- Whether a draw's counts can land on two frames, or on none when the frame was shown.
- Whether waste's join-pass upload clause can double-fire, or fire for a frame that was never drawn.
- atlas_bytes: glyph and icon uploads are counted once per draw and reset; it stays disjoint from uploaded.
- Allocation on the render thread (the preallocated ledger entry, the channel header).
- The tests: would each still pass with the fix removed? Does the seeded generator's referee compute its oracle
  independently of the join code?
- Any new or changed generic fn in gui that takes a closure or element: does it erase at the edge?

You may run filtered tests only, never a full suite. For example:
- `cargo test -p gui --lib field_detect_feedback`
- `cargo test -p gui --lib field_detect_seeded_draw_feedback`
- `cargo test -p gui --lib steady_present_bookkeeping`
- `cargo test -p gui --lib glyph_atlas_bytes`
- `cargo test -p gui-telemetry --lib join`
- your repro target

Final answer: the verdict, PASS or FAIL, then the findings ranked important / plausible / nit / out-of-scope.
Each important finding gives its class, code path, repro code and repro output. Confirm your repro file is
deleted. Be concise.
