# FIELD-TOOL-B r1: Codex findings (reviewer 16830cb8, archived)

Verdict: FAIL, six IMPORTANT findings. Kept here so a verifier can re-run them.

1. **Systemic.** The timeline loses an exact present join when the frame's shown duration clips. `frame_present` rebuilds identity from t0 + shown_ns, and the Rust writer clips that duration to u32. The frame row says None while the keyed action row says present 1.
   - Code: detect.rs:66, record.rs:433, rum.rs:327, field_profile.py:900, :1024.
2. **Minor.** Interaction counts a lost GPU timing (GPU_LOST, 32) as a measured 0, the same as GPU_TIMED (16) with 0 ns, and includes it in the mean.
   - Code: record.rs:628, field_profile.py:1184, :1215.
3. **Minor.** The timeline drops the OS-window key from long tasks: (7, 10) and (8, 10) both print as frame 10.
   - Code: rum.rs:273, field_profile.py:1050, :1109.
4. **Systemic.** `flame --interaction key --format trace` emits the same physical frame twice when two keyed inputs share a frame.
   - Code: field_profile.py:1471, field.py:334, field_profile.py:1741.
5. **Minor.** The ADR §7 dedupe key, (session, kind, window_index), collapses distinct frames logs: spills and batches share a window index. The reader keeps them by payload digest.
   - Code: ADR line 381, window.rs:593, :750, field_profile.py:482.
6. **Systemic.** The class 11 referee accepts a reader that drops the estimated shown-by flag (8).
   - Code: record.rs:625, field_profile.py:1044, :1180, field.py:766.

Claude (round 1) also found: `frame_present` returns None when two presents share a shown time (`resolve_shown`, present.rs:614-633), where the sender's rule picks the lowest present_seq with commit >= frame.commit.

## Repro (run with `python3 -I tools/repro_cdx.py` from tools/, then delete)

```python
import base64
from collections import Counter
import contextlib
import io
from pathlib import Path
import struct
import sys
from types import FunctionType, SimpleNamespace
from unittest.mock import patch
import zlib

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import field
import field_profile as fp


def present(flags, seq, start, shown):
    return (struct.pack("<BBHIQQQQQQII", 2, flags, 1, 0, 4, start, shown,
                        start + 1, start + 2, shown, seq, (shown - start) // 1000)
            + b"\x01" + struct.pack("<IQ", seq, start))


s = fp.Store()
record = bytearray(384)
struct.pack_into("<BBHHHQQQII", record, 0, 1, 1, 7, 0, 0, 10, 4, 1, 1, 1)
struct.pack_into("<III", record, 80, 0xFFFFFFFF, 0, 1)
shown = 5_000_000_001
raw = (b"\x02\x01" + record + b"\x01" + bytes(7) + b"\x07\x00\x02"
       + present(32, 1, 1, shown) + present(17, 2, shown, shown + 10_000_000))
s.add(dict(kind="frames", session_id="s", window_index=0, frames=1, presents=2,
           blob=base64.b64encode(zlib.compress(raw)).decode()))
for seq, frame in [(1, 10), (2, None)]:
    s.add(dict(type="action", session={"id": "s"}, action={"id": str(seq), "type": "click"},
               context={"window": 7, "frame": frame, "input_seq": seq, "present_seq": seq}))
for window in (7, 8):
    s.add(dict(type="long_task", session={"id": "s"}, date=0,
               long_task={"id": str(window), "duration": 50_000_000},
               context={"window": window, "frame": 10}))
session = s.find("s")
session.finish()
rows = fp.timeline_rows(session)
frame_row = next(r for r in rows if r["kind"] == "frame")
action_row = next(r for r in rows if r["kind"] == "action" and r["frame"] == 10)
print("Present for (window 7, frame 10) expected=1; actual=",
      (frame_row["present_seq"], action_row["present_seq"]), " (frame row, action row)", sep="")
print("GPU lost/timed-zero expected=[None, 0.0]; actual=",
      [r["gpu_ms"] for r in fp.interaction_rows([session])], sep="")
print("Long-task keys expected=[(7, 10), (8, 10)]; actual=",
      [(r.get("window"), r["frame"]) for r in rows if r["kind"] == "long_task"], sep="")

fixtures = fp.Store.load([fp.FIXTURES])
a = next(s for s in fixtures.ordered() if s.version == "0.3.0")
records = field.trace_records(SimpleNamespace(interaction="key", page=None, window=None), a)
events = fp.to_trace(a, records)["traceEvents"]
counts = Counter((e["name"], e["ts"]) for e in events if e["name"].startswith("frame "))
print("Trace slices for one frame expected=1; actual=", max(counts.values()), sep="")
groups = Counter((l["session_id"], l["kind"], l["window_index"]) for l in a.frames_logs)
print("Distinct frames logs per documented dedupe key expected=1; actual=", max(groups.values()), sep="")

def ignore_estimated_flag(fn):
    return FunctionType(fn.__code__, {**fn.__globals__, "PRESENT_ESTIMATED": 0},
                        fn.__name__, fn.__defaults__)


def run_obs():
    files = {}
    read_bytes = Path.read_bytes
    def read(path):
        return files[path] if path in files else read_bytes(path)
    out = io.StringIO()
    with (patch.object(Path, "mkdir"), patch.object(Path, "write_bytes", lambda p, b: files.update({p: b})),
          patch.object(Path, "write_text", lambda p, t: files.update({p: t.encode()})),
          patch.object(Path, "read_bytes", read), patch.object(field.shutil, "which", return_value=None),
          contextlib.redirect_stdout(out)):
        code = field.selftest_obs()
    return code, out.getvalue().splitlines()[-1]


estimated = lambda: sum(bool(r.get("estimated")) for r in fp.timeline_rows(a))
print("Unmodified referee", run_obs())
before = estimated()
with (patch.object(fp, "timeline_rows", ignore_estimated_flag(fp.timeline_rows)),
      patch.object(fp, "interaction_rows", ignore_estimated_flag(fp.interaction_rows))):
    print("Broken estimate decoder expected rejection; actual", run_obs())
    print(f"Estimated presents expected={before}; actual={estimated()}")
```

Observed on round 1:

```text
Present for (window 7, frame 10) expected=1; actual=(None, 1) (frame row, action row)
GPU lost/timed-zero expected=[None, 0.0]; actual=[0.0, 0.0]
Long-task keys expected=[(7, 10), (8, 10)]; actual=[(None, 10), (None, 10)]
Trace slices for one frame expected=1; actual=2
Distinct frames logs per documented dedupe key expected=1; actual=6
Unmodified referee (0, 'selftest-obs: 112/112 passed')
Broken estimate decoder expected rejection; actual (0, 'selftest-obs: 112/112 passed')
Estimated presents expected=1; actual=0
```

Note: item 5's expected value changes after the fix, because the documented key will include the payload digest.
