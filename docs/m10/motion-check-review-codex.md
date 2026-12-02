# MOTION-CHECK · Codex round 1

**Verdict — two IMPORTANT findings.** Both reproduced with the public `Scenario::check_motion_tick` entry point, plain and with `GUI_COLD_CHECK=1`.

## 1. The referee accepts an undeclared one-refresh flash on a moving element

In a 64×64 scenario I moved a 40×40 black box down 20 px over 200 ms. Its only declared transition was a linear transform. Two timers injected a defective paint by setting its background to white at 32 ms and back to black at 48 ms. With one continuous checker, the GPU red channel at (20,20) was **0, 255, 0** at 16, 32 and 48 ms. That pixel stayed well inside the box throughout. All three checks returned `Ok`. The temporary `repro_codex_motion::undeclared_flash_in_translating_box` asserted both the verdicts and the readbacks.

The cold frame re-resolves layout and repaints, but it reads the current application state and clones the live motion history (`crates/gui/src/app.rs:1421`). The gallery then uses the whole cold image as the declared pose. A changing background therefore appears in the reference even when the declaration explains only translation. At `crates/gui/src/testing/motion_check.rs:88` the changing reference pixel excuses the flash. The existing two-pixel flash test supplies no pose and exercises a different branch. The gallery also samples its expected transform and opacity with the same `moving_at` used by the compositor (`app.rs:2750`, `compositor/compose.rs:138`). Agreement alone cannot establish the declared curve.

Keep the repro as a generator case. The reference needs to explain the specific pixel change from the declared properties, timing and pre-change content. The moving box with a constant fill should pass, and the injected interior flash should fail at 32 ms.

## 2. The previous-commit comparison can reject a correct UI update

In a 32×32 scenario I settled a white box, called `s.act("update", || dark.set(true))` to change its bound fill to black, and called `check_motion_tick` at 16,666,666 ns. It returned `previous-commit-ui` in both modes. The previous commit correctly rendered white and the updated UI correctly rendered black. The temporary `repro_codex_motion::uncommitted_style_change_is_treated_as_a_compositor_error` pinned the failure.

At `crates/gui/src/app.rs:2719`, the comparison tests a frame-request flag and the absence of a due timer. Neither establishes that both frames represent the same UI state. The UI render can also deliver mail, and a preceding UI frame can leave stage or measurement work pending. Preserve the previous-commit comparison for the same input and layout state. Exercise a pending write and a legitimate exit retirement alongside a deliberately incorrect projection of an unchanged commit.

## Triage of the five gallery reds

I reran each selected page with seed 17 in both modes. Each failed at the reported nanosecond. I then copied the two commits, applied each to a fresh compositor, composed at the failing clock and rasterized whole scenes. The independent pair reproduced the reported count of differing pixels on **all five pages**. The retained-canvas readback is sufficient to see these differences. Their causes differ.

| Page and time | Fresh pair | What changes at the commit boundary |
|---|---:|---|
| Alert dialog, 200 ms | 130 pixels | The projected zoom reaches scale 1. The UI retires the moving record and records snapped button geometry. One button moves from x=629.4844 to x=629 and its width from 80.515625 to 81. This is a real terminal pose mismatch. |
| Dialog, 200 ms | 1,996 pixels | Same zoom-to-rest boundary. The old surface starts at x=267.5 and the new recording at x=268. Descendant borders and shadows snap too. The painter enables descendant snapping when the moving matrix goes away (`paint.rs:2047`). |
| Drawer, 16.667 ms | 788 pixels | Both compositions have two moving nodes and the same 418 px panel offset. The old panel effect has no region. UI paint recomputes a 960×36 region at y=604 as the drawer enters the viewport (`paint.rs:1973`). The difference covers its handle. This is a real mid-slide projection discrepancy. |
| Sheet exit, 833.333345 ms | 4,385 pixels | The old commit already has zero moving records. It still contains 28 chunks with the sheet translated 384 px. The UI retires the subtree and leaves 13 chunks. The old sheet's shadow reaches seven pixels back into the viewport. Equality across this structural change is a referee model error. Whether the declared slide should carry the shadow farther is a separate visual question. |
| Sonner, 850.000006 ms | 4,190 pixels | Six moving records retire. Fractional boxes painted under a moving transform become snapped resting recordings (`layout/place.rs:313`, `paint.rs:2047`). One icon is recorded at y=581 with a −68 px translation, then at y=514 in the resting recording. This is a real one-pixel terminal jump. |

These are headless presentation-path comparisons. They establish which pixels can change when a UI commit lands. They do not establish which commit a particular physical refresh presented.

## Historical controls and gate

The split blur/tint fixture and the copied-commit retained-exit toggle passed their red/green assertions in both modes. They cover blur, the 150 ms menu and the 64 ms dialog with independent analytic or empty-frame references. These fixtures call `MotionCheck::frame` directly. Their success does not establish that the generic gallery pose independently catches the same mutations. I also ran the cached pre-fix docs test binary (`docs-96a05afd3044dd82`). Sonner failed at the original 450 ms hover in both modes. The current page passes that point and reaches the separate 850 ms mismatch.

The gallery has a fixed page list and bounded per-interaction sample counts. The pixel history holds two samples per interaction. The fixed seed reproduced the five verdicts. The projection deliberately advances the scenario's live headless compositor, and the subsequent reference captures reuse its GPU and glyph cache (`app.rs:2717`). Fresh-compositor rerasterization rules out that reuse as the sole cause of these five reds. I did not measure gallery-wide peak memory or wall time.

`tools/check.sh --motion` is suitable as an opt-in diagnostic. Its command selects the docs tests only and inherits the caller's cold-check setting. Before making it a default gate, pin both repros, distinguish legitimate state changes from projection defects, and require the historical red/green controls and the gallery to pass in the intended modes.

## Round 2

**Finding 1 — FIXED.** I recreated the 40×40 translating box and its two fill timers. In both plain and cold runs the 16 ms frame passed, the 32 ms frame failed with `32000000ns pop`, and the pixel at (20,20) read black, white and black at 16, 32 and 48 ms.

**Finding 2 — FIXED.** I recreated the pending fill write after settling the white 32×32 box. In both runs `check_motion_tick` accepted the update at 16,666,666 ns and the center pixel changed from white to black.

**Pose independence verified.** I traced `declared_scene` through `motion::declared` and the UI declaration fork through `referee::ui`. Both evaluate the recorded tracks in `motion/referee.rs` without calling `moving_at`, `Curves::at` or production `progress`. I ran `motion_check_detects_terminal_pose_lost_from_a_commit` plain and cold. For the 150 ms menu fade, forcing live playback progress to 0.9 at 50 ms triggered `declared-projection`. The same sample passed with the mutation disabled. I removed the temporary repro after verification.
