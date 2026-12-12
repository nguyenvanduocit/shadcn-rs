# Review r1 of ADR-0052 and ADR-0053: Claude (Opus), 2026-12-12

Brief: docs/m10/review-adr-0052-0053-brief.md. Read-only design review; no cargo run. Codex's report: review-adr-0052-0053-r1-codex.md.

**Verdict: FAIL.** 9 IMPORTANT findings: 7 in one ADR, 2 that concern both (failure-class numbering, the transform handoff). Citations checked: 13 in ADR-0052 and its note, 16 in ADR-0053 and its note; all quote correctly except the Flutter intrinsic reading (I3). The LayoutNG citation is accurate, but the ADR leaves out part of what those lines say (I1).

## Merge with Codex (orchestrator, 2026-12-12)

| Claude | Codex | Issue |
|---|---|---|
| I1 Cx lacks question kind, child style, structure, sizing mode, parent_size | #1 (axis, containing block) | 1044 (both; I1 is the wider statement) |
| I2 fault fallback by history breaks cold equality | #4 | 1047 |
| I3 Flutter intrinsics misread | #12 | 1055 |
| I6 nearest-curve distance draws buried edges | #6 | 1049 |
| I9 class numbering | N1 | 1059 |
| P "sd far from the edge" | #7 | 1050 |
| P "hit with clips" | #8 | 1051 |
| I4, I5, I7, I8 and the other plausibles, nits, out-of-scope | Claude only | new issues, see the board |

Spot-checked by the orchestrator: `Moving` holds only curves, transform, above, opened (frame.rs:646-654), so I5 stands; ADR-0052:262 and :597 say "stored inline up to 32 bytes" and "unchecked after", so I4 stands; naga is at gui/Cargo.toml:112 (dev section per the reviewer).

## IMPORTANT

**I1. ADR-0052 §4, §5, §13 (P0, P4). Architectural.** Moving `typed.rs` and CSS behind the trait "as it is", with identical boxes, `Passes` and `Stats`, cannot work with the `Cx` the ADR defines. Root cause: the `Cx` surface was copied from the peers' propose-and-size model, not from the inputs our algorithms read.
- The ADR: "This is the whole of what a layout may read" (0052:163); "It sees no CSS style" (:213); `Proposal { width: Limit, height: Limit }` (:126); no question-kind argument (:155).
- `line()` and `stack()` read the question kind: `typed.rs:1030-1032` maps input to `Q::Width`, `Q::Both` or `Q::Layout`, with early returns on width-only questions (`:1270-1275`, `:1436-1440`, stack `:1753-1758`, `:1782`).
- They read each child's own style in `gather` (`:1115-1170`): margins, own min and max with `box_sizing`, a padding-and-border floor used by the shrink loop without asking the child, and `stretch`.
- They read the child's structure: `free_cross = c.children.is_empty() && ...`, `l.reads()`, `width_reads_height` (`:1141-1150`, `:1351`). `List` reads `view.node.list_origin` (`:1040`).
- CSS questions carry more than two limits: flex asks `sizing_mode: SizingMode::ContentSize` (`flex.rs:925`, `:1716`, `:1818`, `:2370`; `grid.rs:1860`); cache keys include `parent_size` (`cache.rs:142-146`) and the mode (`cache.rs:233-245`); answers differ by sizing mode (`engine/mod.rs:1318-1327`, issue 91).
- LayoutNG's read set includes "The list of children ... and their respective style objects" (`references/chromium/.../layout/layout_ng.md:24-25`).
- Consequence: either each built-in gets a private `Cx` extension (option 4, rejected at 0052:627, planned only for Block), or the algorithms change and P0/P4's identical-count gates fail.

**I2. ADR-0052 §9, research row 4. Architectural.** Fault recovery by past results breaks "every step equals a cold rebuild" and the ADR's class 51. Text: panic → "last good answer at that proposal (zero on first mount). Its children keep their last boxes" (0052:391); placement debt "keeps its last box" (:395); class 51 forbids scratch history as an input (:506-508); research row 4 promises "cold-equal for every other node" (note:217). Scenario: `row(|r| { r.hug(A); r.hug(B) })`, A a user layout answering 100 px, B at x=100; A's bound value changes and A panics; live A answers 100 and B stays at 100; cold A answers 0 and B is at 0; `GUI_COLD_CHECK=1` fails on B. Fix: a faulted node answers by a deterministic rule the cold path also uses.

**I3. Research §2 Flutter.1, §4 row 1; ADR-0052 §3. Long-term.** "Flutter does (d+1)·N, 64x at d=64" misreads Flutter: intrinsics are cached per node by dimension and argument (`box.dart:1121-1122`), and a nested `RenderIntrinsicHeight` asks nothing once its height is tight (`proxy_box.dart:830-833`), so on the proposed `INTRINSIC-MEASURE` shape Flutter does one intrinsic and one layout per leaf, our target. The note admits "not measured here" (:230-231). "≤ 2 per leaf at any depth" also overstates: §3 keeps D095's 6 measures per strict node and up to 19 below a bridge root (0027:455-456).

**I4. ADR-0052 §4, §15. Minor.** "Checked once at insertion and unchecked after" (0052:597), slots "stored inline up to 32 bytes" (:262): an unchecked downcast needs `unsafe`, forbidden in gui (`Cargo.toml:17`); a checked `downcast_ref` makes a vtable call per slot read, against "dyn at most once per user-code call, never per read" (AGENTS.md). Fix: keep `Vec<L::Slot>` inside the erased layout so no slot is downcast.

**I5. ADR-0052 §8, research row 7. Minor.** "A re-run that only moves children hands the old and new placements to the existing motion path (`Moving`, `layout/place.rs`)", "0 layout runs per animated frame" (0052:375-377): no such path exists. `Moving` holds only curves, style transform, above, opened (`frame.rs:646-654`), built only from style motion (`place.rs:1048-1053`). Nothing interpolates positions between two layouts (no FLIP tracks). Target 7 needs a designed mechanism, including how hit testing and the cold check see a child mid-flight.

**I6. ADR-0053 §3.2, §3.3, §10. Architectural.** Coverage from distance to the nearest curve is wrong wherever curves lie inside the filled region (nonzero fills with overlapping or self-intersecting contours), and the referees cannot catch it. Slug's shipped coverage sums crossings and clamps (`slug.wgsl:148-150`). Scenario: a pentagram (§8's "star") or two overlapping same-direction rectangles, `NonZero`: along buried edges in winding-2 regions `sd → 0⁻`, coverage falls toward 0.5 (seams), and the border band (:171), inset shadow (:175) and `FillIn.sd` (:263) draw along them. The oracle computes distance by brute force over all segments (:503-505), the same flaw; the GPU referee exempts pixels within 1 px of the oracle edge (:515-516).

**I7. ADR-0053 §3.1, §3.3, T3. Minor.** `HitArea::Stroke { width }` hits `abs(sd) ≤ w/2 + slop` (:177), centred on the outline; the painted border is `−w < sd ≤ 0` (:171), inside it. With w=4, no slop: sd=−3 painted not hit, sd=+1.5 hit not painted; T3's "0 disagreements" (note:220) cannot hold. The width is declared twice, which §6 rejects for S3.

**I8. ADR-0053 §9, new class "48". Minor.** "Does any pipeline, atlas page, mask or cache entry get created inside a frame's deadline the first time a feature appears? ... the count must be 0" (:477-480), but a new outline's shadow is rendered into a mask cached in a shadow atlas on first draw (:174) and its blob is encoded and uploaded when it first appears (:156-158); §7.1's first frame counts ≥ 1. Narrow the class (pipelines, atlas page allocation).

**I9. Both ADRs. Minor.** Classes collide: the register ends at 47 (`failure-classes.md:282`); ADR-0052 defines 48–52 (:499-511); ADR-0053 defines 48–50 (:477-490) and cites "class 49" (:154), "50" (:239), "48" (:320); the research note §6 too. Give 0052 48–52, 0053 53–55, update every reference.

## PLAUSIBLE

- **Morph with a shadow or clip.** Each morph frame has a new laid key, so the shadow mask is re-rendered and blurred each frame and the atlas fills with per-frame entries (classes 13, 46); "≤ 2 KB per frame" (0053:534-535) ignores it. Who lerps shader uniforms under `.transition(FILL)` is unspecified; on the UI thread it is per-frame UI work.
- **`FillIn.sd` far from the edge.** Bands hold curves "within `reach`" (0053:141-142), so deep-inside `sd` is undefined or clamped: a silent value change for user shaders. (= Codex #7)
- **Footprint filtering at the conic seam.** `fwidth(t)` on a wrapping `t` is ~1 at the seam, so the footprint integrates the whole ramp and draws a line of its average colour; the 16×16 oracle would flag it.
- **Hit with clips.** Hit needs shape ≥ ½ and clip product ≥ ½ (`clip.rs:529-551`); paint multiplies; near a shape edge meeting a clip edge they disagree beyond 1/64 px; T3 over-claims. (= Codex #8)
- **Placement turn vs style transform.** If the placement turn shares a transform node with the style transform, the compositor's `Curves` overwrite it, order undefined. ADR-0053 §8 says a layout "turns or scales" a child; ADR-0052 offers only rigid turns.
- **Per-child turned transform spaces.** Each turned child is its own hit space; spaces are refit once a frame at O(S) (`clip.rs:640-648`); a long list of turned rows does per-row work each frame.
- **Slow user code.** Neither ADR names a fault for a user layout or shader that loops slowly (threat model).
- **Clock-read fault** detected only "on a layout worker" (0052:213); a non-parallel run lays out inline (`typed.rs:966-968`).
- **Answer size.** `Guides` (four named guides, each with a `&'static str`) sits in every `Answer` and cache entry; §15's performance consult does not cover it.
- **`intrinsic()` run count.** Probe, then the wrapper's Exact measure in measure mode, then layout: 3 runs per leaf unless the cache serves that Exact measure from the probe.

## NIT

- `naga` is a dev-dependency (`crates/gui/Cargo.toml:108-115`); "the copy wgpu already links, no new dependency" needs a normal dependency (plus `wgpu-naga-bridge`).
- `OutlineSource` has no `Hash` bound, yet the key is "hash(source value ...)".
- `ChunkKind` pipelines are built one after another (`chunk/runtime.rs:908-911`), not "on parallel worker threads".
- "About 23 levels" for 10⁷ items is log₂ n; the B+ `SumTree` is shallower.
- "AccessKit takes a rectangle": our code already sets bounds plus an `Affine` (`access.rs:1749-1751`).

## OUT-OF-SCOPE

- Slug glyph blobs are "let go when unused for a few frames" (`gpu/slug.rs:4-5`): an age counted in frames (class 46 hazard) on the existing text path.
- `check_passes` counts only in debug (`typed.rs:535-537`), as the ADR notes.
