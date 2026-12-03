# STY-LYRA independent review, round 1

**Verdict: IMPORTANT findings.**

1. **The badge constructor breaks existing callers.** In `crates/shadcn/src/badge.rs:25`, `badge` now returns `Badge`, and its `child` method returns the same builder. I compiled the external caller `fn existing_badge() -> gui::Div { badge(BadgeVariant::Outline).child("Ready") }`. Rust returned E0308, “expected `Node<Vec<Element>>`, found `Badge`”. This is the signature pattern used by the stress scene’s `status_badge`, which now needs an explicit `into_div()`. The new entry point needs to coexist with the original constructor to satisfy the brief’s additive API requirement.

2. **The comparator can discard a complete specimen or count page decoration as component geometry.** In `crates/shadcn/examples/docs/verdict.rs:548`, `reference_crop` samples pixel (0, 0). At line 435, `judge` uses that color to identify ink on both sides and rejects an empty result. I exercised the production crop and ink functions in the PoC with a solid 2 × 2 specimen. On uniform light and dark pages, an interior specimen measured 2 × 2. Placing it at the page origin and cropping to its bounds yielded no ink. With a 6 × 4 crop over a horizontal page gradient or a contrasting patch of background imagery, the same interior specimen measured 6 × 4. This can reject a matching pair or distort the size penalty. These are constructed boundary cases. None of the 389 recorded Lyra reference rectangles covered the page origin.

3. **Keyboard focus gives destructive buttons the ordinary border color.** In `crates/shadcn/src/button.rs:340`, the focused branch selects `ColorRole::Ring` for every variant. The pinned React `style-lyra.css:166` specifies `focus-visible:border-destructive/40`. I mounted a default-size destructive button, focused it with Tab and inspected its painted border in both schemes. The border was opaque gray in each. The expected border used the destructive color at alpha 0.4. The button height, destructive background and 1 px focus-ring width passed in the same probe.

4. **A pressed Lyra toggle paints the wrong theme role.** In `crates/shadcn/src/toggle.rs:202`, a pressed toggle selects `t.accent`. The pinned React `style-lyra.css:1314` specifies `bg-muted` for both pressed selectors. I mounted a pressed outline toggle and set the theme’s accent to its destructive color while retaining its muted color. The fill turned red in light and dark. React’s muted role remained light gray and dark gray respectively. The 32 px height, 1 px outline and input border color matched, isolating the fill.

5. **Compact-tier spacing fields bypass D186’s registration rule.** I extracted the `.cn-pagination-content` and `.cn-sidebar-content` gaps from all eight pinned React sheets in handoff order. Their pixel values were `4/2/4/2/2/4/4/4` and `8/0/8/0/0/8/8/8`. Both follow the exact compact-tier split named in `docs/m10/styles-brief.md`. Inspecting their declarations showed a flat `Parts::pagination_gap` at `crates/shadcn/src/design/parts.rs:185` and an untagged `SidebarParts::content_gap` at line 1196. Neither has the required `Ladder:` prefix. Pagination and sidebar read those fields at `pagination.rs:43` and `sidebar.rs:355`. The interim D186 rule places these cells on the component’s own struct and registers their Vega steps, s1 and s2.

All 14 fresh Vega badge, accordion, progress and marker scores equalled their baseline rows. The 18 Lyra button and toggle gallery demos scored 100/100 in each scheme at the default palette. The interaction probes reproduced both color defects plain and cold. In both modes the Vega-to-Lyra switch retained the open accordion and selected tab with zero setups and unmounts, and opening one panel executed three bindings with either one or 100 rows. Badge inset order and explicit direct-icon sizing also passed. Captures used port 5330, and the temporary PoC source was removed.

## Round 2

**Verdict: NOT PASS.** The original contrasting-patch repro still produces a silent wrong score. All four repros gave the same results plain and with `GUI_COLD_CHECK=1`.

| Round 1 finding | Status | Observed result in both runs |
|---|---|---|
| 2. Comparator background | **NOT FIXED** | The 2 × 2 origin specimen now scores 100. For the contrasting-patch case, the reference has a 6 × 4 gray page decoration at (3, 2), exactly covering the crop, with the same 2 × 2 specimen at (4, 3) as the native image. All exterior samples are white, so `reference_crop` accepts white at `crates/shadcn/examples/docs/verdict.rs:547`. The scorer measures 6 × 4 reference ink against 2 × 2 native ink and returns **13.33/100** without an error. |
| 3. Destructive button focus | **FIXED** | Tab focus painted the destructive color at alpha 0.4 in both light and dark Lyra. |
| 4. Pressed toggle fill | **FIXED** | With the accent set to red, the pressed outline toggle retained the muted fill in both light and dark Lyra. |
| 5. D186 spacing registration | **FIXED** | The eight pinned sheets matched the field declarations in Vega/Nova/Maia/Lyra/Mira/Luma/Rhea/Sera order. `PaginationParts::gap` carries `Ladder: space s1` and 4/2/4/2/2/4/4/4 px. `SidebarParts::content_gap` carries `Ladder: space s2` and 8/0/8/0/0/8/8/8 px. Both components read the registered fields. |

Finding 1 was closed by the orchestrator’s ruling. The temporary verification source was deleted after the runs.

**Orchestrator ruling on finding 2 (round 2).** Closed. The remaining case is a reference whose grey area exactly
fills the crop while the native image has no such area. A comparator can't tell that from a specimen that really
has a filled background, and in this repro the two images genuinely differ (6 × 4 filled vs 2 × 2), so a low score
is correct, not silent corruption. The origin case, the one that discarded a matching pair, is fixed. STY-LYRA r2:
PASS.
