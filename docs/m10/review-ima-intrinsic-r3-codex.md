# IMA-INTRINSIC r3 Codex verification

**PASS. The r2 D437 finding is FIXED under D438.** Intrinsic sizing and single-line placement now use the same basis, minimum and hypothetical-size functions. The unmodified r2 stack assertion still fails in both modes because it requires the same outer constructor. D438 explicitly allows separate callers. The shared-function mutation and the stale-row control distinguish these two conditions.

I verified the uncommitted r3 changes over `54b7767f` on macOS. This was a verify-only review. All commands below used `export SHADCN_RS_AGENT=IMA-INTRINSIC`. Engine locations are relative to `crates/gui/src/layout/engine/`.

## D437 call path

I combined the reduced Rust repro from [r1](review-ima-intrinsic-r1-codex.md) and the unchanged `d437_item_construction` from [r2](review-ima-intrinsic-r2-codex.md) in `crates/gui/tests/poc_ima_r3_codex.rs`.

```sh
export SHADCN_RS_AGENT=IMA-INTRINSIC
cargo test -p gui --test poc_ima_r3_codex d437_item_construction -- --exact --nocapture --test-threads=1
GUI_COLD_CHECK=1 cargo test -p gui --test poc_ima_r3_codex d437_item_construction -- --exact --nocapture --test-threads=1
```

Both runs exited 101 with the same trace.

```text
keyword=true width=40
construct_items intrinsic=true layout=true row::generate=true
keyword=false width=30
construct_items intrinsic=true layout=false row::generate=true
D437 requires the same item constructor for both phases
test result: FAILED. 0 passed; 1 failed
```

The old assertion checks for `flex::construct_items` under `flex::form_lines` during placement. The keyword control takes that route. The basis case still reaches `row::compute` at `mod.rs:2865`, then `generate` and `flex_base_size` at `row.rs:1153,1180`. The style-read stack ends before the inline sizing functions run. [D438, correction 6](ima-intrinsic-r2-brief.md) specifies which functions these callers must share in lines 69–85. I verified that requirement directly.

### Shared arithmetic — PASS

```sh
rg -n 'flex_item::|flex_basis|styled_basis|box_sizing|minimum|clamp|hypothetical' crates/gui/src/layout/engine/{flex_item,flex,row,intrinsic}.rs
```

| Rule | Definition in `flex_item.rs` | General flex and intrinsic in `flex.rs` | Fast placement in `row.rs` |
|---|---|---|---|
| Box adjustment, adjusted basis, basis floor | 9, 20, 32 | 834, 1032, 1323 | 586, 630, 747 |
| Automatic and resolved minimum | 40, 45 | 1108, 1330–1331 | 709, 753–754 |
| Hypothetical inner and outer size | 58–72 | 1337 | 774 |
| Contribution limits, line length, target clamp | 87–118 | 1631, 1477, 1802 | 795, 860, 1006 |

`intrinsic.rs:580–581` delegates to `flex::intrinsic`, which calls `construct_items` at `flex.rs:1279`. The shared helpers are inline, accept resolved inputs, and perform no child calls, allocation or dynamic dispatch. I found no independent production calculation of these flex-basis rules in either file. The remaining box constraints in `intrinsic.rs:381–457` and `row.rs:346–386,458–472` size the node itself. The row also resolves style inputs, distributes free space and sizes the cross axis. The deliberately stale branch at `row.rs:766–773` is test-gated.

### Shared mutation and stale local copy — PASS

I kept the r2 style observer and used fresh rows for the pair and for actual placement in the 800 × 600 block. I set `trace_variant` on the item before each query, cleared the stack log before placement and read both the row and its first child's layout. The placement stacks stayed the same across variants. Both modes produced these widths in pixels.

| Item and variant | Min and max | Row | Placed item |
|---|---|---:|---:|
| Keyword, normal or stale row | 40, 40 | 40 | 40 |
| Basis 100, maximum 30, normal | 30, 30 | 30 | 30 |
| Same basis, `UnclampedFlexItem` | 100, 100 | 100 | 100 |
| Same basis, `StaleRowBasis` | 30, 30 | 30 | 100 |

Removing the maximum solely in `flex_item.rs:67–70` moved both endpoints and the placed item together. Bypassing that helper solely in the row left the parent correct and made its child overflow by 70px. The Chrome comparison caught the child error.

```sh
cargo test -p gui --test poc_ima_r3_codex d438_call_path -- --exact --nocapture --test-threads=1
GUI_COLD_CHECK=1 cargo test -p gui --test poc_ima_r3_codex d438_call_path -- --exact --nocapture --test-threads=1
cargo test -p gui --test poc_ima_r3_codex stale_against_chrome -- --exact --nocapture --test-threads=1
GUI_COLD_CHECK=1 cargo test -p gui --test poc_ima_r3_codex stale_against_chrome -- --exact --nocapture --test-threads=1
```

`d438_call_path` passed twice. The deliberate negative control compared the stale output directly to the normal Chrome expectation. It exited 101 twice as expected.

```text
  left: ([30.0, 30.0], [30.0, 100.0])
 right: ([30.0, 30.0], [30.0, 30.0])
```

I also rendered the checked-in fixture with Chromium 145.0.7632.109. It checked the row and child at every integer maximum from 21 through 99 under both width keywords. All 158 combinations matched.

```sh
plutil -extract CFBundleShortVersionString raw ~/.cloakbrowser/*/Chromium.app/Contents/Info.plist
~/.cloakbrowser/*/Chromium.app/Contents/MacOS/Chromium --headless --disable-gpu --disable-extensions --no-first-run --disable-background-networking --dump-dom "file://$PWD/crates/gui/tests/typed_layout/intrinsic_chrome.html" | grep '<body>'
```

```text
145.0.7632.109
"flexmin-content":[40,40]   "max":[30,30]   "inflexibleRows":[]
```

## Regression checks — PASS

All nine original repros passed plain and cold. The permanent tests also passed, including `crates/gui/tests/typed_layout/intrinsic_chrome.rs:203–265` for the shared mutation, the original stale case and 32 seeded maximums.

```sh
cargo test -p gui --test poc_ima_r3_codex review_ -- --nocapture --test-threads=1
GUI_COLD_CHECK=1 cargo test -p gui --test poc_ima_r3_codex review_ -- --nocapture --test-threads=1
cargo test -p gui --test typed_layout -- --exact intrinsic_chrome::d437_item_construction intrinsic_chrome::intrinsic_generator_rejects_a_stale_row_basis intrinsic_chrome::review_root_abs intrinsic_chrome::review_calc intrinsic_chrome::review_wrap_history intrinsic_chrome::review_flex intrinsic_chrome::review_keyword intrinsic_chrome::review_float intrinsic_chrome::review_grid intrinsic_chrome::review_ratio intrinsic_chrome::review_available --test-threads=1
GUI_COLD_CHECK=1 cargo test -p gui --test typed_layout -- --exact intrinsic_chrome::d437_item_construction intrinsic_chrome::intrinsic_generator_rejects_a_stale_row_basis intrinsic_chrome::review_root_abs intrinsic_chrome::review_calc intrinsic_chrome::review_wrap_history intrinsic_chrome::review_flex intrinsic_chrome::review_keyword intrinsic_chrome::review_float intrinsic_chrome::review_grid intrinsic_chrome::review_ratio intrinsic_chrome::review_available --test-threads=1
```

```text
Original r1 repros    plain 9 passed, 0 failed     cold 9 passed, 0 failed
Permanent tests       plain 11 passed, 0 failed    cold 11 passed, 0 failed
Wrap cache            16 entries at 16, 64 and 256 resizes in both modes
```

## Release benchmark — PASS

Both schedules recorded **145,005 misses**, one below the 145,006 limit. The one-minute load stayed below the 10 logical CPUs.

```sh
cargo run --release -p gui --example layout_bench -- 5000 measure
for i in {1..7}; do
  GUI_LAYOUT_THREADS=1 /usr/bin/time -l "$(tools/bin/target-dir)/release/examples/layout_bench" 5000 cold1 7
done
```

```text
benchmark 5.2: 5000 rows, 60003 nodes, layout pool of 7 threads
LAYOUT-BENCH-MEASURE cold 5000 rows sequential: layout_misses 145005 leaf_measures 60000
LAYOUT-BENCH-MEASURE cold 5000 rows parallel: layout_misses 145005 leaf_measures 60000
```

My median over seven single-thread invocations was 7,275,267,873 retired instructions per seven cold layouts. Relative to the [handoff](ima-intrinsic-handoff.md#r3) before value of 7,311,703,049, the ratio was 0.99502, within the proposed #1097 multiplier of 1.01. I relied on the handoff for that baseline and the broader generator, Taffy fixture and five oracle runs. I ran only the focused verification described above.

I removed the temporary repro. No production source or git history changed.

PASS
