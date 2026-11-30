# PORT-base round 1 review

**FAIL.**

### Important

1. **Card content can mount outside its owning card.** At `crates/shadcn/src/card.rs:134`, `CardSection::fill` returns an unbranded `Div`. At line 140, `section` accepts a different element as the callback result. An application can retain the filled node and mount it under a sibling. This violates K6 even with just one card and ordinary safe Rust. The existing header compile-fail example exercises a different path.

Full check, run with `cargo test --locked -p shadcn --test qa_portbase`:

```rust
use gui::prelude::*;
use gui::{Scenario, div};

#[test]
fn card_content_cannot_mount_in_a_sibling() {
    let mut s = Scenario::measuring(|| {
        let mut escaped = None;
        let card = shadcn::card(|c| c.section(|section| {
            escaped = Some(section.fill(div(), |s| s.content(|p| p.child("escaped"))));
            div()
        }));
        div().child(card).child(shadcn::kbd_group().child(escaped)).into_element()
    }, 320, 160, 1.0).unwrap();
    s.settle().unwrap();
    assert!(s.locate("escaped").is_err(), "card content mounted inside the sibling kbd group");
}
```

```text
test card_content_cannot_mount_in_a_sibling ... FAILED
thread 'card_content_cannot_mount_in_a_sibling' (15026756) panicked at crates/shadcn/tests/qa_portbase.rs:15:5:
card content mounted inside the sibling kbd group
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.73s
```

2. **Two avatar checks were deleted.** The `needs_root!` invocations at `crates/shadcn/tests/parts_need_roots.rs:61` lost both image and fallback orphan cases. The API now rejects orphan construction at compile time. The replacement example at `crates/shadcn/src/avatar.rs:14` tests swapping two root scopes. Preserve the two former cases as compile-fail checks on orphan construction.

Full deletion check and output:

```python
from pathlib import Path
from subprocess import check_output
path = "crates/shadcn/tests/parts_need_roots.rs"
old = check_output(["git", "show", "HEAD:" + path], text=True)
new = Path(path).read_text()
for name in ("an_avatar_image_outside_an_avatar_reports_it", "an_avatar_fallback_outside_an_avatar_reports_it"):
    print(name, "HEAD", old.count(name), "working tree", new.count(name))
```

```text
an_avatar_image_outside_an_avatar_reports_it HEAD 1 working tree 0
an_avatar_fallback_outside_an_avatar_reports_it HEAD 1 working tree 0
```

3. **The PORT-base completion row fails its test-count ratchet.** The row at `docs/m10/score.tsv:7` records 2,843 tests. After removing the review fixture, the full check `python3 tools/score.py` exited 1. The tree was shared and changing, so the source of the count difference is undetermined.

```text
  port      legacy sites 705 (0 = K8 may start), run-once sites 77, tests 2838
  RATCHET tests 2843 -> 2838 (must only go up)
```

### Other findings and coverage

No additional plausible, nit or out-of-scope findings. Probed class 18 theme and design reads, focus and keyboard behavior, accessibility relations, node identity during popup retargeting, part ownership, test migration and scoreboard ratchets. The primitives targets `blocks`, `structure`, `form_time_field` and shadcn targets `parts_need_roots`, `theme_reactive`, `theme_groups` all passed plain and with `GUI_COLD_CHECK=1`. Visual floors and release measures were not independently rerun.

Deleted `crates/shadcn/tests/qa_portbase.rs` and verified both permitted temporary test paths were absent.

## Orchestrator note (2026-11-30)

Finding 3 is resolved outside PORT-base. The 2843 in the score row counted reviewers' temporary `qa_` test files. `score.py` now skips `qa_`/`poc_`/`repro_` files, the row is corrected to 2838, and no tracked file lost a `#[test]` compared with HEAD. Findings 1 and 2 go to PORT-base round 2.

## r2 verify

**PASS.**

- **Finding 1 — FIXED.** The original card repro now fails compilation with E0308 on the replacement `Div` and E0277 on mounting the captured section under the sibling. The permanent `card_content_in_sibling` and `cross_card_sections` fixtures passed. Rustc also rejected mounting captured Alert description and Item content parts under a sibling (E0277). The Empty link escape is covered by the passing `empty_link_in_sibling` fixture. The single temporary `qa_portbase.rs` was deleted and its absence verified.
- **Finding 2 — FIXED.** Separate trybuild fixtures exercise the original orphan avatar image and fallback calls. All 15 compile-fail fixtures and all 75 `parts_need_roots` tests passed plain and with `GUI_COLD_CHECK=1`.
- **Finding 3 — FIXED.** After cleanup, `python3 tools/score.py` exited 0 with 2,853 tests and zero base legacy sites.
- **Issue 170 — FIXED.** The port assigned the compound input a hug slot, producing the 457 × 36 result recorded in `docs/issues.tsv:171`. The horizontal group now gives it the remaining width. The compound-input geometry test passed on this checkout. I spot-checked the saved Vega verdict for `InputGroupWithButtonGroup.vue`: toolkit and Chrome both measured 332 × 36, with score 100 and 0.0% difference.
