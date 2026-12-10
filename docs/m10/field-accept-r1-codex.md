# FIELD-ACCEPT r1 — Codex findings (reviewer 541a05a2, archived)

Verdict FAIL, two IMPORTANT. Kept here with full repro code for the r2 verify-only pass.

## 1. IMPORTANT · systemic — default wheel scrolling on the UI thread loses the Scroll cause

A wheel handler that returns `false` lets the engine scroll normally. An 18 px wheel step reshaped the
offset-bound text once, but the frame reported cause bits `6` (Input | Signal) with no Scroll bit (`8`).
The frame is then ineligible for `scroll-row-work`.

Path: app.rs:3669 (wheel routed to UI) → interact.rs:3005 (handler declines) → interact.rs:3083
`scroll_by` → interact.rs:1831 `holder.add` → scroll.rs:817 signal write. The detector requires the Scroll
bit at profile/detect.rs:517.

```rust
#[test]
fn ui_default_wheel_is_scroll() {
    use gui::prelude::*;
    let mut s = gui::Scenario::measuring(|| {
        let h = gui::ScrollHandle::new();
        gui::div().height(80.).width(140.).overflow_y(gui::style::Overflow::Scroll)
            .track_scroll(&h).on_wheel(|_| false)
            .child(gui::div().height(800.).child(gui::text_bound(move || format!("{}", h.offset().1))))
    }, 200, 200, 1.).unwrap();
    s.settle().unwrap();
    s.hover(20., 20.);
    s.frame("hover").unwrap();
    assert!(s.wheel(18.));
    let r = s.frame("wheel").unwrap();
    println!("shapes={} causes={}", r.shaped, r.record.cause_bits());
    assert_ne!(r.record.cause_bits() & 8, 0, "default scrolling needs Scroll");
}
```

Observed r1: `shapes=1 causes=6`, assertion failed.

## 2. IMPORTANT · systemic — the investigator referee accepts the wrong detector frame

Changing one field of `explain` output (first `scroll-row-work` flag moved from frame 49 to 48, which has
no detector flag) still passed the referee. The referee takes the expected frame number from the tool it
checks (field_referee.py:30-51).

```rust
#[test]
fn rejects_wrong_detector_frame() {
    let status = std::process::Command::new("python3")
        .args(["-B", "-c", r#"
import json, sys
from pathlib import Path
from unittest.mock import patch
sys.path.insert(0, "tests/support")
import field_referee as r
c = Path("/Volumes/Build/shadcn-rs/agents/FIELD-ACCEPT/native-live-20261210T010748Z")
s = "edaf45fa-9b52-45a7-a9e5-a6d1208a26e3"
real = r.subprocess.check_output
def mutant(args, **kw):
    if args[2] == "flame":
        return ""  # verify reads the existing unmodified flame export
    report = json.loads(real(args, **kw))
    rows = report["detector_frames"]
    assert not any(f["frame"] == 48 for f in rows)
    next(f for f in rows if f["frame"] == 49)["frame"] = 48
    return json.dumps(report)
with patch.object(r.subprocess, "check_output", mutant):
    r.verify(c/"pull", s, c)
"#])
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .status().unwrap();
    assert!(!status.success(), "referee accepted frame 48 for detector frame 49");
}
```

Observed r1: referee printed `scroll-row-work f48 ...` and accepted. Note: if r2 changes the referee's
API (`verify` signature, subprocess use), adapt the repro to apply the same one-field change to whatever
input the referee reads from the tool under test.

Run: `SHADCN_RS_AGENT=REVIEW-ACCEPT-cdx cargo test --offline -p gui-telemetry --test repro_cdx -- --nocapture`.
