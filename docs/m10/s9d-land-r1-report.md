# S9D-LAND round 1

The scoped Vega verdict scored 100/100 across 26 demos. All 26 matched the working-tree floor. Seventeen exceeded the committed floor, including ItemGroupDemo (0.0 to 100.0). The committed column is a historical floor, not an isolated measurement of the five hunks.

| Demo | Committed floor | Working-tree floor | Measured |
|---|---:|---:|---:|
| AlertDemo.vue | 27.5 | 99.7 | 99.7 |
| AlertDestructive.vue | 70.3 | 100.0 | 100.0 |
| BadgeDemo.vue | 46.5 | 100.0 | 100.0 |
| BadgeSecondary.vue | 89.1 | 100.0 | 100.0 |
| BadgeDestructive.vue | 12.2 | 100.0 | 100.0 |
| BadgeOutline.vue | 82.2 | 100.0 | 100.0 |
| ItemDropdownDemo.vue | 100.0 | 100.0 | 100.0 |
| ItemDemo.vue | 30.9 | 100.0 | 100.0 |
| ItemIconDemo.vue | 53.4 | 100.0 | 100.0 |
| ItemVariantDemo.vue | 8.6 | 99.9 | 99.9 |
| ItemAvatarDemo.vue | 24.3 | 100.0 | 100.0 |
| ItemGroupDemo.vue | 0.0 | 100.0 | 100.0 |
| ItemHeaderDemo.vue | 66.6 | 99.9 | 99.9 |
| ItemImageDemo.vue | 3.5 | 99.8 | 99.8 |
| ItemLinkDemo.vue | 31.4 | 100.0 | 100.0 |
| ItemSizeDemo.vue | 34.5 | 100.0 | 100.0 |
| SpinnerBasic.vue | 100.0 | 100.0 | 100.0 |
| SpinnerDemo.vue | 100.0 | 100.0 | 100.0 |
| SpinnerSizeDemo.vue | 100.0 | 100.0 | 100.0 |
| SpinnerColorDemo.vue | 100.0 | 100.0 | 100.0 |
| SpinnerBadgeDemo.vue | 83.4 | 100.0 | 100.0 |
| SpinnerButtonDemo.vue | 100.0 | 100.0 | 100.0 |
| SpinnerEmptyDemo.vue | 100.0 | 100.0 | 100.0 |
| SpinnerCustomDemo.vue | 100.0 | 100.0 | 100.0 |
| SpinnerInputGroupDemo.vue | 98.2 | 98.2 | 98.2 |
| SpinnerItemDemo.vue | 27.4 | 100.0 | 100.0 |

## Source review

Checked the pinned shadcn-vue source at `d1bf1b3a`. In `style-vega.css`, lines 46–62 give the alert a 10 px icon gap, a two-row icon span, a medium title and a 16 px margin after a non-final paragraph. In AlertDemo.vue the next list's 8 px top margin collapses with that paragraph margin. Lines 107–109 specify destructive badge ink with 10% light and 20% dark fill.

Lines 679–705 give default and small items horizontal/vertical padding of 16/14 and 12/10 px, gaps of 14 and 10 px, unboxed 16 px icons and cropped 40/32 px images. SpinnerItemDemo.vue has a description, so its leading media aligns to the start with a 2 px offset. Corrected the icon variant's stale documentation. Lines 731–737 give default groups a 16 px gap and separators 8 px vertical margins. Compact group spacing remains tracked by S9 issue 197. Issue 188 tracks the fixed-height input text offset.

## Local checks

Independent port-lane Codex review passed with zero IMPORTANT findings across the five files.

- `crates/shadcn/verdict/run.sh alert badge item spinner` judged all 26 references at default Vega light settings before and after the GALLERY renderer migration. Every score in the table reproduced.
- `cargo test --locked -p shadcn --test base_measure` passed plain and with `GUI_COLD_CHECK=1`, eight tests each. Also ran the ninth test, `scheme_switch_measure`, explicitly with `--ignored` in both modes. This suite covers badge theme bindings. The verdict covers the alert, item and spinner renderings.
- The docs example's `--shots` command rendered alert's default frame and spinner's 0 and 125 ms frames plain and cold.
- Five-file rustfmt check passed. The concurrent GALLERY change switched `Render` to `Element`. Adapted both claimed entry points and repeated both shot scripts plain and cold.
- `cargo clippy --locked -p shadcn --all-targets -- -D warnings` passed on the original hunks. Repeated checks during GALLERY's edits still fail outside this claim. The latest run reported 12 docs example errors, including an unused `span` import in field.rs and an unused `said` helper in thread.rs. A green all-target run on the shared tree is pending.

