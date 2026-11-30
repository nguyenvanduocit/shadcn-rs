# S9B round 1 Codex review

**FAIL.** One IMPORTANT finding.

## IMPORTANT — Calendar heading chevrons miss the select hit target

Local interaction regression, failure class 7 (nesting and wrappers). `crates/shadcn/src/calendar.rs:618` puts the inline padding on the parent of the select. At `calendar.rs:647` the LTR chevron is moved into that padding, past the field's edge. The field owns focus and arrow-key handling at `crates/shadcn/src/native_select.rs:250`, while the chevron and its icon pass through pointer input at `native_select.rs:277` and `:283`. The previous layout kept both the inset and the chevron inside the focusable field. The shared `heading_select` helper is used for both the month and year.

Reproduced with `cargo test -p shadcn --test repro_s9b_codex` using this temporary test. Clicking the chevron should focus the same select as clicking the field. The field click is the positive control.

```rust
use gui::prelude::*;
use gui::Scenario;
use shadcn::{CalendarLayout, calendar};

#[test]
fn calendar_month_chevron_focuses_its_select() {
    let mut s = Scenario::measuring(
        || calendar().layout(CalendarLayout::MonthOnly).into_element(),
        400,
        400,
        1.0,
    )
    .unwrap();
    s.settle().unwrap();
    let center = |name| {
        let b = s
            .last()
            .nodes
            .iter()
            .find(|n| n.name == Some(name))
            .unwrap()
            .bounds(gui::inspect::OUTSIDE);
        (b.x + b.width / 2.0, b.y + b.height / 2.0)
    };
    let arrow = center("native-select-icon");
    let field = center("native-select");
    s.click(arrow.0, arrow.1);
    s.settle().unwrap();
    let arrow_focus = s.read(gui::focus::focused);
    s.click(field.0, field.1);
    s.settle().unwrap();
    let field_focus = s.read(gui::focus::focused);
    assert!(field_focus.is_some(), "field center {field:?} must focus");
    assert_eq!(
        arrow_focus, field_focus,
        "clicking the arrow at {arrow:?} should focus the same select as clicking its field at {field:?}"
    );
}
```

```text
assertion `left == right` failed: clicking the arrow at (218.45313, 30.0) should focus the same select as clicking its field at (170.36719, 30.0)
  left: None
 right: Some(FocusId(393219))
test result: FAILED. 1 passed; 1 failed
```

## Other checks

- `cargo test -p gui --test decoration` passed plain and with `GUI_COLD_CHECK=1` (20 passed and one previously ignored in each). This covered repeated and mixed setters (class 6) and a post-mount clip change against a cold frame (classes 9 and 11). The temporary test target also confirmed that transparent text with a solid black background clipped to it produces black glyph pixels on white. The temporary Rust file was deleted.
- The Node ratchet suite passed all seven tests. With a simulated `CardDemo.vue` drop to 70, the ratchet kept the fixture's 99.5 row and the 85 style floor. `compare.mjs` exited 1 against the real baseline and printed `LOWER-THAN-BASELINE card/CardDemo.vue 78.7 -> 70.0`.
- The final clipping code scored 97/100 across all 31 demos in `crates/shadcn/verdict/run.sh --style vega card field radio-group button-group attachment`. The Vega floor in `floor.tsv` is 85 and applies to full runs. All 31 exact scores matched the pre-correction verdict. `FieldResponsiveDemo.vue` scored 36.7 in both runs against a 19.3 baseline. The script exited 1 solely for the previously dispositioned `AttachmentDemo.vue` row at 99.9 versus 100.0 (issue 104 and D109).
- Reviewed class 18 by tracing the changed theme and design reads. The scoped changes introduced no theme or design read in a run-once setup body. The calendar hit-target repro above covers a behavioral consequence of carrying over the reference wrapper geometry.

## r2 verify

**PASS — FIXED.** The original temporary month repro and the permanent month and year tests each passed plain and with `GUI_COLD_CHECK=1`. The permanent tests exercise the original pointer-to-focus assertion and cover both heading layouts. The plain run used `cargo test -p shadcn --test repro_s9b_codex --test calendar_heading`. The cold run executed the same freshly built binaries directly while the second Cargo invocation waited on the shared build lock. The temporary repro was deleted.

All nine calendar scores and the range-calendar score exactly match the saved round-one results. Their mean is 96.75. The saved round-two scoped run scored 99/100 across 31 demos and passed the current per-demo baseline check. The current `floor.tsv` lists 94 for full Vega runs. The other scoped run's sole baseline miss is the accepted AttachmentDemo result of 99.9 versus 100.0 (issue 104, D109).
