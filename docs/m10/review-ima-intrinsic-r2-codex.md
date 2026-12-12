# IMA-INTRINSIC r2 Codex verification

**FAIL. All nine r1 repros are FIXED. One required D437 check fails.** The original inflexible row now has the correct width, but its layout still constructs the item separately from intrinsic sizing. This is the only blocker in this verification.

Reviewed the uncommitted r2 changes over `8d460a05` on macOS. Scope was the nine Codex findings and the three requested D437 checks. Engine locations are under `crates/gui/src/layout/engine/`. Permanent test locations refer to `crates/gui/tests/typed_layout/intrinsic_chrome.rs`.

## D437

### FAIL — shared flex item construction

The r2 brief lines 32–33 require one constructor for the whole flex item in both phases. The general algorithm does this. `flex.rs:351,1288,1308–1371` uses `construct_items<A: Asks>` with `View` for layout and `IntrinsicCx` for contributions. The two implementations are statically dispatched at `flex.rs:1132–1255`.

**Finding 2's actual placement bypasses that constructor.** In the 100px basis, 30px maximum case, `intrinsic.rs:580–581` goes through `flex::intrinsic`. For placement, `mod.rs:2864–2868` accepts the result of `row::compute`. That path calls `generate` and `flex_base_size` at `row.rs:1174,1201`. It independently computes the adjusted basis at `row.rs:591–599,639–641` and the minimum and hypothetical size at `row.rs:765–798`. Compare `flex.rs:833–842,1031–1042,1330–1366`. An ordinary single-line row is outside the two declared exceptions. Sharing these calculations on this path would close the D437 gap while retaining the row's scratch storage.

I traced item style reads during actual placement of the original findings 2 and 3. The keyword control enters the row eligibility check, declines it at `row.rs:574–580`, then reaches the shared layout constructor. The basis case completes on the row path. Both modes gave the following output with exit 101.

```sh
SHADCN_RS_AGENT=IMA-INTRINSIC cargo test -p gui --test poc_ima_r2_codex d437_item_construction -- --nocapture --test-threads=1
GUI_COLD_CHECK=1 SHADCN_RS_AGENT=IMA-INTRINSIC cargo test -p gui --test poc_ima_r2_codex d437_item_construction -- --nocapture --test-threads=1
```

```text
keyword=true width=40
construct_items intrinsic=true layout=true row::generate=true
keyword=false width=30
construct_items intrinsic=true layout=false row::generate=true
D437 requires the same item constructor for both phases
test result: FAILED. 0 passed; 1 failed
```

### PASS — independent cold pair referee

`cold_pair` at lines 137–175 builds a fresh unrounded `TaffyTree` per endpoint, calls Taffy's layout and leaf routines and reads the resulting root width. It never calls `intrinsic.rs`. Lines 197–199 check the raw Taffy control, the live pair and the placed result separately against their respective expectations. The 64-seed test at lines 457–531 detected the stale keyword variant at `intrinsic.rs:116–125`. The separate `trace::cold_answer` at `trace.rs:352–362` still calls the live algorithm for cache replay. It is not the D437 pair referee.

### PASS — bounded resize history

I checked every node on every step of the 1,000-height row/column repro. Peak counts in tree order were **[16, 16, 0, 0]**. The permanent check at lines 534–576 also kept 20 active proposals, hit the first again without another leaf call, then retained at most 16 on each of the next 1,000 changes. `intrinsic.rs:27–58,494–515` protects current-pass entries and applies second chance to prior passes on insertion. The getter at lines 190–192 reads the actual store length.

## Nine r1 findings

Commands A through E below were shared across the rows. Values are logical pixels, with pairs ordered min-content then max-content. For 1–5 I checked both direct probes and actual placement. Every listed permanent test passed in both modes and rejected the recorded r1 failure in the assertion replay.

| # | Result and permanent test | r1 output without fix | r2 output and Chrome 145 control | Fix location |
|---|---|---|---|---|
| 1 | **FIXED** `review_ratio` 299–316 | [60,60] | [120,120] in block and flex | `intrinsic.rs:453–456`, `ratio.rs:495` |
| 2 | **FIXED** `review_flex` 202–234 | 100, 10, 30 at both endpoints | 30, 50, 50 at both endpoints for maximum, minimum and padding | `flex.rs:1225–1247,1330–1366` |
| 3 | **FIXED** `review_keyword` 236–262 | [40,60] for either keyword | [40,40] and [60,60] in row and column. Block and grid controls agree | `intrinsic.rs:112–130`, `flex.rs:1205` |
| 4 | **FIXED** `review_float` 264–282 | [80,130] and [70,70] | [80,80] with clear and [70,120] with a new formatting context | `block.rs:755–825` |
| 5 | **FIXED** `review_grid` 285–297 | [0,0] | [94,94] | `intrinsic.rs:542–544,584`, `mod.rs:2871` |
| 6 | **FIXED** `review_calc` 41–56 | [20,20] | [35,35] | `block.rs:774–777,792` |
| 7 | **FIXED** `review_root_abs` 11–39 | Block [800,800], flex and grid [60,60] | [40,60] for all three roots and all three absolute controls | `mod.rs:3061–3071` |
| 8 | **FIXED** `review_available` 318–338 and `review_tall` 405–417 | Horizontal 21, both axes 84 at height 20 | Horizontal and both axes each gave 84, 21, 84 at heights 20, 80, 20. Chrome's four-cell geometry gave the same widths | `intrinsic.rs:194–206,248–260,269–309` |
| 9 | **FIXED** `review_wrap_history` 58–77 | 16, 64, 256 entries at those resize counts | 16 at 16, 64, 256 and 1,000 resizes. Column width changed from 50 to 30 at height 20 in both engines | `intrinsic.rs:27–58` |

Chrome can check geometry for 8 and 9. The Rust callback inputs and retained entry counts are engine-only observations.

## Commands and outputs

**A. Browser reference for 1–7.** I read the installed bundle version and rendered the local fixture. Relevant fields from the DOM follow.

```sh
plutil -extract CFBundleShortVersionString raw ~/.cloakbrowser/*/Chromium.app/Contents/Info.plist
SHADCN_RS_AGENT=IMA-INTRINSIC ~/.cloakbrowser/*/Chromium.app/Contents/MacOS/Chromium --headless --disable-gpu --disable-extensions --no-first-run --disable-background-networking --dump-dom "file://$PWD/crates/gui/tests/typed_layout/intrinsic_chrome.html" | grep '<body>'
```

```text
145.0.7632.109
ratioblock [120,120]  ratioflex [120,120]
max [30,30]  min [50,50]  padded [50,50]
flexmin-content [40,40]  flexmax-content [60,60]
columnmin-content [40,40]  columnmax-content [60,60]
clear [80,80]  bfc [70,120]  tracks [94,94]  calc [35,35]
block [40,60]  flex [40,60]  grid [40,60]
blockAbsolute [40,60]  flexAbsolute [40,60]  gridAbsolute [40,60]
```

**B. Browser geometry controls for 8–9.** The first control models the height-sensitive leaf with four 21×20 cells. The second runs the same wrapping column in a row through all 1,000 heights and records each change as [height, width].

```sh
html='<style>*{margin:0;box-sizing:border-box}.c{display:flex;flex-flow:column wrap;width:max-content}</style><body>
<div class=c id=t></div><div id=r style="width:300px;display:flex"><div id=c class=c style="width:auto"><div style="width:20px;height:10px"></div><div style="width:30px;height:10px"></div></div></div>
<script>
t.innerHTML="<div style=\"width:21px;height:20px\"></div>".repeat(4)
const tall=[20,80,20].map(h=>{t.style.height=h+"px";return t.offsetWidth})
const sizes=[]
let last
for(let i=1;i<=1000;i++){
 r.style.height=i+"px"
 const w=c.offsetWidth
 if(w!==last)sizes.push([i,w])
 last=w
}
document.body.innerText=JSON.stringify({tall,sizes})
</script>'
url=$(node -p '"data:text/html,"+encodeURIComponent(process.argv[1])' "$html")
~/.cloakbrowser/*/Chromium.app/Contents/MacOS/Chromium --headless --disable-gpu --disable-extensions --no-first-run --disable-background-networking --dump-dom "$url" | grep '<body>'
```

```text
{"tall":[84,21,84],"sizes":[[1,50],[20,30]]}
```

**C. Actual r1 negative control.** The original locally built r1 test executable was still available. I ran it before building the separate r2 repro. Both runs exited 101 with `0 passed; 9 failed`. The table records its values.

```sh
export SHADCN_RS_AGENT=IMA-INTRINSIC
old="$(tools/bin/target-dir)/build/debug/build/gui/08b0fdda61e6d114/out/poc_ima_codex-08b0fdda61e6d114"
ls -lT "$old"
"$old" review_ --nocapture --test-threads=1
GUI_COLD_CHECK=1 "$old" review_ --nocapture --test-threads=1
```

**D. Same nine r1 repros on r2 and the permanent assertions against r1 outputs.** I used the Rust repro in [the r1 report](review-ima-intrinsic-r1-codex.md), checked placement too, repeated the height-sensitive leaf and extended the resize loop to 1,000. I separately replayed observed r1 values at the permanent assertion sites in a temporary test. This checks that each permanent test rejects the previous result without reverting production source. It does not claim a rebuild of the permanent module against r1. The replay stops at the first failing assertion per test.

```sh
SHADCN_RS_AGENT=IMA-INTRINSIC cargo test -p gui --test poc_ima_r2_codex review_ -- --nocapture --test-threads=1
GUI_COLD_CHECK=1 SHADCN_RS_AGENT=IMA-INTRINSIC cargo test -p gui --test poc_ima_r2_codex review_ -- --nocapture --test-threads=1
SHADCN_RS_AGENT=IMA-INTRINSIC cargo test -p gui --test poc_ima_r2_red_codex review_ -- --nocapture --test-threads=1
GUI_COLD_CHECK=1 SHADCN_RS_AGENT=IMA-INTRINSIC cargo test -p gui --test poc_ima_r2_red_codex review_ -- --nocapture --test-threads=1
```

```text
r2 plain and cold       9 passed; 0 failed
r1 assertion replay     0 passed; 9 failed in each mode
review_ratio            [60,60] != [120,120]
review_flex             [100,100] != [30,30]
review_keyword          [40,60] != [40,40]
review_float            [80,130] != [80,80]
review_grid             [0,0] != [94,94]
review_calc             [20,20] != [35,35]
review_root_abs         [800,800] != [40,60]
review_available        21 != 84
review_wrap_history     64 resizes retained 64
```

**E. Permanent coverage.** Both commands returned `12 passed; 0 failed; 0 ignored; 0 measured; 154 filtered out`.

```sh
SHADCN_RS_AGENT=IMA-INTRINSIC cargo test -p gui --test typed_layout -- --exact \
  intrinsic_chrome::review_ratio \
  intrinsic_chrome::review_flex \
  intrinsic_chrome::review_keyword \
  intrinsic_chrome::review_float \
  intrinsic_chrome::review_grid \
  intrinsic_chrome::review_calc \
  intrinsic_chrome::review_root_abs \
  intrinsic_chrome::review_available \
  intrinsic_chrome::review_tall \
  intrinsic_chrome::review_wrap_history \
  intrinsic_chrome::intrinsic_resize_history_respects_active_height_queries \
  intrinsic_chrome::intrinsic_generator_checks_fresh_layout_and_detects_a_stale_keyword_rule --test-threads=1
GUI_COLD_CHECK=1 SHADCN_RS_AGENT=IMA-INTRINSIC cargo test -p gui --test typed_layout -- --exact intrinsic_chrome::review_ratio intrinsic_chrome::review_flex intrinsic_chrome::review_keyword intrinsic_chrome::review_float intrinsic_chrome::review_grid intrinsic_chrome::review_calc intrinsic_chrome::review_root_abs intrinsic_chrome::review_available intrinsic_chrome::review_tall intrinsic_chrome::review_wrap_history intrinsic_chrome::intrinsic_resize_history_respects_active_height_queries intrinsic_chrome::intrinsic_generator_checks_fresh_layout_and_detects_a_stale_keyword_rule --test-threads=1
```

<details>
<summary>D437 call-path repro</summary>

Append this test to the r1 report's reduced Rust repro as `crates/gui/tests/poc_ima_r2_codex.rs` and use the D437 command above. The wrapper delegates all style answers to the original style. It only records call stacks for the item. The keyword case is a positive control for the layout stack.

```rust
#[test]
fn d437_item_construction() {
    use gui::layout::engine::{NodeStyle, StyleView};
    use std::cell::RefCell;
    thread_local! { static PATHS: RefCell<std::collections::BTreeSet<String>> = RefCell::new(Default::default()); }
    #[derive(PartialEq)]
    struct Observed(S, bool);
    impl NodeStyle for Observed {
        type Ident = String;
        type Ref<'a> = &'a S;
        #[inline(never)]
        fn view(&self) -> StyleView<&S> {
            if self.1 {
                let b = std::backtrace::Backtrace::force_capture().to_string();
                let frames: Vec<_> = b
                    .lines()
                    .filter(|l| l.contains("::flex::") || l.contains("::row::"))
                    .map(|l| l.trim().to_string())
                    .collect();
                if !frames.is_empty() {
                    PATHS.with(|p| p.borrow_mut().insert(frames.join(" -> ")));
                }
            }
            self.0.view()
        }
        fn display(&self) -> Display {
            self.0.display
        }
        fn reads_parent(&self) -> Size<bool> {
            self.0.reads_parent()
        }
        fn baseline(&self) -> bool {
            self.0.baseline()
        }
        fn calc(ptr: *const (), basis: f32) -> f32 {
            <S as NodeStyle>::calc(ptr, basis)
        }
    }
    let mut both = true;
    for keyword in [true, false] {
        let mut outer = Node::<Observed, Content>::new(
            Observed(
                S {
                    display: Display::Block,
                    ..S::default()
                },
                false,
            ),
            None,
        );
        let mut row = Node::new(
            Observed(
                S {
                    display: Display::Flex,
                    ..S::default()
                },
                false,
            ),
            None,
        );
        row.style.0.size.width = Dimension::max_content();
        let mut style = fixed(20.).style;
        style.flex_basis = length(100.);
        style.flex_shrink = 0.;
        style.min_size.width = length(0.);
        style.max_size.width = length(30.);
        if keyword {
            style = S::default();
            style.size.width = Dimension::min_content();
        }
        row.children
            .push(Node::new(Observed(style, true), keyword.then_some(Content)));
        outer.children.push(row);
        outer.recount();
        PATHS.with(|p| p.borrow_mut().clear());
        outer.compute_root(
            Size {
                width: AvailableSpace::Definite(800.),
                height: AvailableSpace::Definite(600.),
            },
            &mut (),
            Schedule::default(),
        );
        eprintln!(
            "keyword={keyword} width={}",
            outer.children[0].layout().size.width
        );
        PATHS.with(|p| {
            let paths = p.borrow();
            let has = |a: &str, b: &str| paths.iter().any(|f| f.contains(a) && f.contains(b));
            let i = has("::flex::construct_items::", "::flex::intrinsic::");
            let l = has("::flex::construct_items::", "::flex::form_lines::");
            let r = has("::row::generate::", "::row::preliminary::");
            eprintln!("construct_items intrinsic={i} layout={l} row::generate={r}");
            both &= i && l;
        });
    }
    assert!(both, "D437 requires the same item constructor for both phases");
}
```

</details>

Both temporary repro files were removed. No production source or git history changed.

FAIL
