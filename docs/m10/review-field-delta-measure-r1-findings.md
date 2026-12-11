# FIELD-DELTA-MEASURE r1: merged findings (Codex FAIL, Claude FAIL)

Both reviewers confirm:
- In production the clock unification is the same clock (`clock::ticks`). With telemetry off it adds no allocation
  and no lock.
- The scripted flag is testing-only and per thread, and covers both pool entry points.
- 927 numbers are never reused; saturation and 0 = no window are right.
- 928 `ui_work_ns` cannot panic, and the API snapshot is +1 line.
- The release bytes of the scripted gate reproduce the measures.tsv rows exactly.

F1 [IMPORTANT, Codex, run repro in docs/m10/review-field-delta-measure-r1-codex.md §1] profile/pool.rs:214,
   wire.rs:1559: when a pool is attached to a warm window, the first record grows `live` (`push`) on the UI thread
   during a frame that mounts nothing (counts [14,12,12,14]), which breaks D300. Claude's NIT on write.rs:440 (a
   resize assigns a number even with the profile off) is the same mechanism.
   Fix: assign the number with no collection growth during record emission. Keep the counter on `Out` and the
   number in the window's existing profile state, scoped to the attached session, or reserve at attach or window
   mount. Tests, red first: attach after mount, a later window's first record, and a profile switched off.
F2 [IMPORTANT, Codex + Claude, run repros in both reports] tools/field_profile.py:2003-2007, :2030-2060: `to_trace`
   sizes the frame slice by the outer phases but still lays effects and bindings out in sequence, so paint and commit
   end past the frame slice and overlap render. This regressed with D389 (at HEAD the slice and its boxes matched).
   Fix: lay out only UI_WORK plus forgiven in sequence, and draw effects and bindings nested inside their enclosing
   phase without moving the cursor. Add a selftest-obs check that every tid-1 box ends inside its frame slice, red
   first.
F3 [IMPORTANT, Codex, run repro] tools/fixtures/field/make.py:364: a Build-phase Binding goes only into
   ui["bindings"] (the `elif` skips ui["build"]), and effects likewise, so the v3 fixtures under-count build:
   fixture A frame 14 has build 24,778,162 < its Build ops' self sum 24,783,346.
   Fix: charge each simulated op's self time once to its enclosing outer phase, and fill the nested metric as well.
   Regenerate the fixtures and keep the per-phase lower-bound assertion as an independent check.
F4 [PLAUSIBLE, Codex] gui-telemetry/src/measure.rs:440: the run-twice test skips `blob`, so different blobs of equal
   length would pass. Fix: assert the complete `sent_logs` vectors are equal, and keep `differing` for diagnostics.
N1 [NIT, Claude] layout/engine/attr.rs:526-531: the pool test sets the span clock with no drop guard, so a failed
   assert leaves the flag set on the main thread under --test-threads=1. Use the measure's `Clock` guard.
N2 [NIT, Claude, class 39] attr.rs:86-96: `swap_window` mixes stamps from two clocks when the clock is scripted;
   production uses one clock. Fix it if cheap (stamp parked_at and now on the same clock), otherwise note it.
N3 [NIT, Claude] the gate's bytes differ between debug and release (Scrolling 385,652 vs 386,361). Say in the doc
   comment and in the measures.tsv note that the rows are release.
N4 [NIT, Claude] wire.rs `Stamp::since`: if the timebase is (0,0), every phase time becomes u64::MAX. Guard it so it
   gives 0, never a silently huge value (library code must not silently change a value).
N5 [NIT, Claude] pool.rs `Windows::gone`: if `f.out` is borrowed, the entry stays for the session. Note it, or retry
   at the next frame.
N6 [NIT, Claude, class 11] show that the full-entropy referee catches a broken sender (one that drops a detector
   frame).
