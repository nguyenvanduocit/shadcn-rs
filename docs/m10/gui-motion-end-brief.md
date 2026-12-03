# GUI-MOTION-END: no pop when a motion ends; the motion gate goes default-on (2026-12-03)

**Why.** MOTION-CHECK (commit 9855736b) found four real engine glitches that a user sees as a one-frame jump. Their
tests are pinned and ignored with the issue rows in `docs/issues.tsv`:
- **Snap on transform retirement** (rows 283, 284, 285, 288): dialog and alert-dialog at the 200 ms end of the zoom,
  and Sonner at 850 ms. While a node moves, its edges paint unsnapped. When the motion retires, the still paint snaps
  them (`paint.rs:2047` descendant snapping, `layout/place.rs:313`, `device_rounded`), so the frame at the deadline
  jumps up to 1 px. The minimal gui repro is `noop_timer_does_not_mask_a_fractional_zoom_endpoint`.
- **Drawer mid-slide** (row 286): at 16.7 ms the UI paint recomputes a 960×36 effect region at y=604 as the drawer
  enters the viewport (`paint.rs:1973`), while the compositor's copy of the old commit has none. The handle differs.
- **Gate gap** (Claude r2 verify, `docs/m10/motion-check-review-claude.md`): in
  `examples/docs/motion_check.rs`, a page whose exemption matches is skipped, and `walk` stops at its first `?`. So
  exit, reopen and re-enter on dialog, alert-dialog, drawer and Sonner are never checked by the gate.

**Goal.** A motion's last frame equals its first resting frame, and a moving frame equals a still frame where nothing
moves. Then the motion gate runs by default.

**Design questions** (answer them in the research note before coding):
- Where should snapping live so the moving and resting paint agree? Options: snap in the same space while moving and at
  rest; or never snap descendants of a transformed node and keep it unsnapped at rest when its parent ends a transform.
  Chromium (cc: snapping under transforms, `ShouldSnapToPixel`) and Flutter both handle this; read how, and where each
  breaks. Two peers at most, using refx.
- The effect region: compute it from the declared full extent, not from the visible intersection, so it doesn't change
  mid-slide.

## Deliver
1. Research note `docs/research-2026-12-03-gui-motion-end.md`.
2. Un-ignore the pinned reds: they fail first, then pass. Extend the presence/motion generator with fractional
   positions and transform retirement.
3. The fixes, with vega verdict unchanged on the affected demos: dialog, alert-dialog, sheet, drawer, sonner,
   popover, dropdown-menu, plus a few resting pages (card, button, input). Fractional sub-visible differences follow
   the NIT rule, but a resting frame must not move.
4. The gate:
   - Exemptions no longer stop a page's walk; the walk continues past the known tick.
   - Once rows 283–288 close, there are no exemptions left.
   - Then make `tools/check.sh` run a bounded motion subset by default, under about 60 s: the overlay pages plus
     sonner and a hover page. Keep `--motion` for the full gallery.

**Lane: engine.** Write the research note and the red tests first, then get a Codex + Claude review. Cap 3. Claims:
`crates/gui/src`, `crates/gui/tests`, `crates/shadcn/examples/docs/motion_check.rs`, `tools/check.sh`, this brief, and
the research note. Use `VERDICT_PORT=5600`. Don't commit.

## Verification record

The old build reproduced all four gallery failures at their pinned times and the minimal zoom at 200 ms. The revised default gate exercises eight page walks including Sonner hover, collapse and re-entry. It passed plain and cold. The full gallery passed plain. On the requested ten pages all 33 Vega scores matched the per-demo baseline, including the nine existing scores below 75.

Codex round one reproduced a fade-only retirement at fixed scale and a 1536-square layer allocation in a 32-square viewport. Both fixes passed verification. Claude verified the allocation bound, gate and generator changes. A targeted GPU cache check additionally found that cropping a layer already small enough to keep invalidated its texture during a transform. Such layers keep their original extent.

### Round two

- On the round-one engine an idle declaration changed 69 pixels at 1.5× scale, 54 at 25° rotation and 12 at 0.49 px translation. All three differences were zero on the cached parent GUI build `93aae6d52bd594a0` and are zero with the live-track predicate. Dropping TRANSFORM at 50 ms froze the old compositor at its previous pose on the 66 ms check. Both regressions failed plain and cold before the fix.
- The D188 fixture renders a 0.95× ↔ 1× scale with fractional child edges. In both directions the first and deadline frames match independent cold mounts byte for byte. A reversal at 50% preserves the displayed pose and returns to the source pixels. The cached single-grid build `7a38358dafe7f075` failed the source check plain and cold. Forcing the flight chunk at the deadline also fails the destination comparison in both directions. The measure reports zero UI chunk recordings during flight.
- The seeded fixture draws source and destination transforms independently, retargets before retirement and switches the transition list while a run is live. All 10 motion checks and 22 presence tests passed plain and cold.
- Combining a 0.49 px translation with a 1× → 1.5× scale exposed a second use of the recording grid. The destination chunk moved to its resting coordinates while its matrix still turned about the flight origin. The combined fixture failed at the deadline plain and cold. Propagating the destination's fractional displacement to its property geometry made both readbacks byte-exact with zero flight recordings.
- Transform seeds 17, 191 and 997 also draw a fractional device-pixel translation and a scale change together. Each deadline render matches an independent static mount byte for byte. Resetting just the matrix pivot to the flight origin makes every comparison differ. All three seeds passed plain and cold, including seed 191 at 1.5× device scale.
- All 34 scores on the 11 requested Vega pages match the current baseline exactly. A second shoot on port 5600 used the release binary containing the fractional placement fix. During verification the React fixture update raised ButtonWithIcon from 94.2 to 100 and ButtonLoading from 51.4 to 100. Both scores match their updated rows.
- Updated the five trigger labels changed by the gallery migration. The bounded eight walks then passed in 15.40 seconds plain and 17.41 seconds cold. The full gallery passed in both modes (358.12 and 552.98 seconds). Clippy passed on the GUI library and both test targets.
