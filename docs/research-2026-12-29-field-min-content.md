# A field's min-content width under a percentage (D573)

Question: how narrow does a row get that holds a field of `width: 100%`? From Cove T-251: an applet's settings row
("Ask me above", an input, "GB") beside a button stayed as wide as the input's own width.

## The specification

[CSS Sizing 3](https://drafts.csswg.org/css-sizing-3/) §5.2.1: a percentage width or max-width of a *replaced* box that
depends on its containing block's own width is taken of zero in the box's min-content contribution, and as the
property's initial value in its max-content one. The rule also holds for the content-based automatic minimum. The box's own
minimum still holds, and `calc(50% + 50px)` counts 50px. §5.2.2 lists the HTML elements it is for besides images: `input`
of any type not like a button, `select`, `textarea`, `progress`, `meter`, `marquee`. It leaves max-width open for
these: [csswg-drafts #6348](https://github.com/w3c/csswg-drafts/issues/6348), open, tracks whether browsers can do it.

## Chrome 145

Blink has two rules (tag 145.0.7632.0, `third_party/blink/renderer/core/layout`):

- `length_utils.cc`, `ComputeMinAndMaxContentContributionForReplaced`: an image, on a percentage width **or** max-width.
- `block_node.cc`, `ContentMinimumInlineSize`: a text control, on a percentage **width** only, and only while the control
  has its fixed size (`ApplyControlFixedSize`), which `field-sizing: content` turns off.

The second sets the min-content *size*, not the contribution, so it also is the automatic minimum of a field in a flex
container with a width. Field widths measured, 64 px left for the field, input at Inter 16px (187 px by itself):

| Style | row in a row | flex item | fit-content box | grid auto column |
|---|---|---|---|---|
| `width: 100%` | 64 | 64 | 64 | 64 |
| `width: calc(100% - 20px)` | 64 | 64 | 44 | 44 |
| `width: 100%; min-width: 90px` | 90 | 90 | 90 | 90 |
| `max-width: 100%` | 187 | 164 | 187 | 187 |
| `max-width: calc(100% - 20px)` | 187 | 144 | 167 | 167 |
| `width: 720px; max-width: 100%` | 720 | 164 | 720 | 720 |
| none | 187 | 187 | 187 | 187 |
| an image 190 px wide, `width: 100%` | 190 | 164 | 64 | 64 |

The last row is why a field is not `Measure::replaced`: in a row that has a width, an image's automatic minimum is its
own width, a field's is zero.

A textarea of a fixed size does as the input. One with `field-sizing: content`, which shadcn's has, is not compressed: its
longest word holds the box, as a paragraph's does. gui's multi-line field is always sized by its text.

## In gui

Every min-content question to a leaf that reads no height goes through `query` and `BoxWidths`
(`crates/gui/src/layout/engine/intrinsic.rs`): the pair a container hugs by, a flex item's automatic minimum, a grid's
columns. Images do not (`height_reading_leaf`), so D493's rule in `engine/leaf.rs` never reached a field. The field's rule
is applied where its kept content pair is turned into its box's widths, so the field's own pair does not depend on it;
the pairs its ancestors keep do, and an edit of the field clears them as any style edit does.

One corner differs from Chrome: a `calc()` that adds more pixels than the field is wide by itself (`calc(100% + 240px)`
on a field of 166). Chrome's min-content width is then 240 beside a max-content width of 166. gui's pairs never have a
minimum over their maximum, so gui answers 166 for both. A box that hugs the field is 166 in both; a flex container or an
auto column is 240 in Chrome and 166 in gui, which is what gui gave before.

Fixtures: `field_compressible` (the rows above; the max-width ones too, so they stay), `field_in_rows` (shadcn's padding
and border, Cove's row, the image beside the field) and `textarea_min_content` in `crates/gui/tests/chrome_one_pass`.

Found on the way: gui measures a multi-line field's min-content width by wrapping its text at 0, so it is zero where
Chrome keeps the longest word (#1273).
