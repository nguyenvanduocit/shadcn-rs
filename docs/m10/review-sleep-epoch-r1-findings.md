# SLEEP-EPOCH r1 review findings

## Claude (sonnet, subagent) — PASS
NITs: field_profile.py:818-819 sorts views/actions by date (a backward wall step reorders them); field_profile.py:1178
falls back to mono_of_date(log.date) through the first anchor for logs without t0_ns (off by the sleep after one);
field.py:733 harmless. Out of scope: worker/conserve.rs field_send_c_rejected_group_isolated flaked once in parallel.
Confirmed: telemetry is off under GUI_REPLAY; anchors bounded; ~25 B per RUM event for mono_ns.

## Codex (gpt-6.2-sol high, paseo 169deb15) — FAIL, 2 IMPORTANT, both reproduced

1. architectural — Buffered records and retained views dated an hour late.
   a. The producer queues a frame without waking the worker (pool.rs:241 throttles wakeups to 250 ms; the worker waits
      without a deadline). On resume the worker installs the new sample before draining (worker.rs:589, wall.rs:76) and
      the new anchor starts 1 ns after the previous sample, so a pre-sleep frame gets the post-sleep offset.
   b. After 64 more jumps the oldest anchor is evicted and `take` extends the oldest surviving one back to zero
      (wall.rs:93, :102); a retained view recomputes `date` from its mono start on each snapshot (rum.rs:137, :488), so
      its date moves forward by the sleep.
   Repro (ran; `crates/gui-telemetry/tests/repro_codex.rs`, includes src/wall.rs via #[path] with a testkit FakeClock):
   ```rust
   let mut wall = Wall::new(sample(0, 0));
   let before_sleep = sample(100, 0);
   wall.take(sample(200, 3_600_000));
   let queued_date = wall.date(before_sleep.mono_ns);          // expected EPOCH+100, got EPOCH+3_600_100
   let view_start = sample(200, 3_600_000);
   let first_revision = wall.date(view_start.mono_ns);
   for n in 1..=64 { wall.take(sample(200 + n * 1_000, (n + 1) * 3_600_000)); }
   let latest_revision = wall.date(view_start.mono_ns);         // expected first_revision, got +3_600_000
   // sample(mono_ms, slept_ms) = Sample { mono_ns: mono_ms*1e6, epoch_ms: EPOCH + mono_ms + slept_ms }
   ```
   Output: `queued frame expected 1796000000100, got 1796003600100` / `same view expected 1796003600200, got 1796007200200`.

2. systemic — A backward wall-clock step reverses the investigator's page and input order: Session.finish() sorts
   views and actions by date (field_profile.py:818); page_names() (:780) and interaction_rows() (:1421, :1322;
   field.py:1027) expose that order even when every event has context.mono_ns. Repro (ran, stdin):
   ```python
   import field_profile as fp
   store = fp.Store(); epoch = 1_796_000_000_000
   for kind in ("view", "action"):
       for i, date in ((1, epoch + 1000), (2, epoch - 8000)):
           store.add({"type": kind, "session": {"id": "demo"}, "date": date,
                      kind: {"id": f"{kind}-{i}", "name": f"page-{i}", "type": "click"},
                      "context": {"mono_ns": i * 1_000_000_000, "input_seq": i}})
   s = store.find("demo"); s.finish()
   assert (s.page_names(), [r["input_seq"] for r in fp.interaction_rows([s])]) == (["page-1", "page-2"], [1, 2])
   # got ['page-2', 'page-1'] and [2, 1]
   ```
NIT: `sessions` text output omits the rules version when all shown sessions share it (field_profile.py:1089).

## Merge (orchestrator)
Codex 2 = Claude's first NIT, now with a repro: IMPORTANT. Codex 1: kept; Claude's "no RUM event in that stretch"
argument does not cover frame records queued without a wake, nor views re-dated after eviction. Root cause: the
worker infers when a sleep happened after the fact; only the producing UI thread knows (gui::clock::begin_frame
already re-anchors WALL_EPOCH on a jump > 1 s at each frame, clock.rs:456-468).
