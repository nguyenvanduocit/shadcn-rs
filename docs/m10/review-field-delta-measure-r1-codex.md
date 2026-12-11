# FIELD-DELTA-MEASURE r1, Codex review (copied by the orchestrator)

FAIL — three reproduced findings and one gap in the determinism test.

## 1. [IMPORTANT] crates/gui/src/profile/pool.rs:214, wire.rs:1559 — the first record from an already-mounted window allocates on the UI thread
Attaching a fresh profile pool to a warm window leaves its dense-number table empty. The next unchanged frame calls
`window_number` from `finish`, and `self.live.push((salt, n))` grows the vector during that frame. D300 allows an
allocation only for the first intern of a new site or name at mount, and this frame mounts nothing. The whole-frame
count differs by 2; the code path accounts for one of them.

Fix: keep the session counter on `Out` and cache the assigned number with the window's existing profile state, scoped
to the attached session, so assignment increments a scalar and grows no collection during record emission. Cover
attaching after mount as well as a later window's first record.

```rust
#[global_allocator]
static HEAP: gui::heap::Counting = gui::heap::COUNTING;

#[test]
fn first_record_of_a_warm_window() {
    let mut s = gui::Scenario::measuring(|| gui::text("warm"), 160, 80, 1.0).unwrap();
    s.settle().unwrap();
    for _ in 0..4 {
        s.frame("same").unwrap();
    }
    let (sink, mut feed) = gui::profile::pool();
    sink.attach();
    let mut counts = Vec::new();
    for _ in 0..4 {
        let (_, heap) = gui::heap::measure(|| s.frame("same").unwrap());
        counts.push(heap.unwrap().allocations);
        feed.drain(|_, _| {});
    }
    assert_eq!(counts[0], counts[1], "{counts:?}");
}
```
Output: `assertion left == right failed: [14, 12, 12, 14]` (FAILED).

## 2. [IMPORTANT] tools/field_profile.py:2030, :2040 — exported traces place commit after the UI frame has ended
`to_trace` computes the frame duration from the six outer phases plus forgiven time, but its phase cursor still
advances through `effects` and `bindings` as separate intervals. A 4 us binding nested in a 10 us build pushes the
end of commit to 15 us, while the frame ends and render begins at 11 us.

Fix: advance the UI cursor through the outer phases and forgiven time only, and show nested work as attribution
inside its enclosing phase. Test that every outer UI box ends by the frame boundary and render starts at it.

```python
import sys
from types import SimpleNamespace as NS
sys.path.insert(0, "tools")
import field_profile as fp

s = NS(id="test", service="app", version="1", names=NS(page=lambda _: "page"))
r = dict(frame=1, commit=1, page=1, cause_bits=0, detectors=0, jank=0,
         missed_vblanks=0, t0_ns=0, render_ns=1000, gpu_ns=0, shown_ns=0,
         entries=[], ui=dict.fromkeys(fp.UI_FIELDS, 0))
r["ui"].update(build=10000, bindings=4000, commit=1000)
events = {e["name"]: e for e in fp.to_trace(s, [r])["traceEvents"]}
end = events["commit"]["ts"] + events["commit"]["dur"]
print(f"frame ends {events['frame 1']['dur']} us, commit ends {end} us")
assert end <= events["frame 1"]["dur"]
```
Output: `frame ends 11.0 us, commit ends 15.0 us`, then AssertionError.

## 3. [IMPORTANT] tools/fixtures/field/make.py:364 — the version 3 fixture generator drops binding work from build time
A Build-phase `Binding` goes only into `ui["bindings"]`; the `elif` skips adding it to `ui["build"]`. With the
outer-only sum that work vanishes from the simulated turn. Effects stored only in `ui["effects"]` have the same
problem. In fixture A, one build is reported shorter than the sum of its own Build ops' self times.

Fix: charge each simulated op's self time once to its enclosing outer phase, and also fill the nested metric for
bindings, effects and shape. Regenerate the fixtures and keep the per-phase lower-bound assertion as an independent
check.

```python
import sys
sys.path[:0] = ["tools/fixtures/field", "tools"]
import make

s = make.Sim("a", make.SESSIONS["a"])
s.run()
for f in s.frames:
    ops = [e for e in f["entries"] if make.fp.PHASES[e["phase"]] == "Build"]
    bound = sum(e["self_ns"] for e in ops)
    assert f["ui"]["build"] >= bound, (f["frame"], f["ui"]["build"], bound,
                                        f["ui"]["bindings"])
```
Output: `AssertionError: (14, 24778162, 24783346, 17018)`.

## 4. [PLAUSIBLE] crates/gui-telemetry/src/measure.rs:440 — equal-length but different blobs escape the run-twice check
The test compares captured blocks, selected log fields and the total encoded length, and explicitly skips `blob`.
Two runs with identical input blocks and same-sized but different sender output would pass.

Fix: assert equality of the complete `sent_logs` vectors, and keep `differing` for diagnostics when it fails.

Crate-private repro, not run (needs private API). Insert this after the second `run(case)`, with `b_minute` mutable:
```rust
let log = b_minute.sent_logs.iter_mut()
    .find(|log| log.get("blob").and_then(|v| v.as_str()).is_some())
    .unwrap();
let mut blob = log["blob"].as_str().unwrap().to_owned();
let replacement = if blob.starts_with('0') { "1" } else { "0" };
blob.replace_range(..1, replacement);
log.insert("blob".to_owned(), serde_json::Value::String(blob));
```

## Also checked, no finding
- Calibration: 469,082 scripted vs 453,193 quiet real-clock bytes (+3.5%).
- No defect found in tick conversion, worker clock propagation, dense-number reuse and saturation, or short and
  foreign-version records.
