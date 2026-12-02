# GUI-BACKDROP: the modal backdrop flashes after close and pops its blur on open (the user, 2026-12-02)

The user ran the sample app and reported "issue when modal shown/hide". The orchestrator reproduced it in the app with
a Scenario that plays motion and captures one frame every 33 ms. The probe is
`crates/shadcn/examples/app/tests.rs::probe_modal_frames`, marked `#[ignore]`; it writes
`target/app-video/modal/*.png`.

The measurements below track two values in a page region behind the overlay: its mean brightness (248.5 is clear,
224.3 is dimmed) and its edge energy (about 67,858 is sharp, 3,127 is blurred). Every modal shows both defects: the
data row `dialog`, the ⌘K `command_dialog` and the notifications `sheet`.

1. **Ghost after close.** On close, the dim fades out correctly, and the frame after the exit ends is clear and sharp.
   For each modal, the next 2 frames (dialog, palette) or 5 frames (sheet) are dimmed and blurred again (224.3 / 3127),
   then go clear for good. The frames are 0018 → 0019/0020 → 0021 and 0062 → 0063–0067 → 0068.
2. **Blur pops on open.** The dim fades in over four frames (240 → 231 → 226 → 224) while the background stays
   sharp. The blur appears only in the last frame (61,056 → 3,127). Upstream applies the blur to the overlay
   element, and the overlay's opacity animates, so in Chrome the blur fades with the dim.

The cause is in gui, which the three shadcn components share: the overlay layer's backdrop filter and its exit or
presence, compositor frames drawn without the UI, and a backdrop region cached past its layer's removal. Find the
state transition that brings the backdrop back after the exit ends, and why the blur ignores the layer's opacity.

**Lane: engine** (AGENTS.md).
- Write a research note `docs/research-2026-12-02-gui-backdrop.md`. Cover how Chromium handles a backdrop-filter under
  an animated opacity and a removed layer: cc `RenderSurface`, backdrop filter bounds, and its damage and invalidation.
  Use `refx peers`, and read two peers at most.
- Write red tests for the failure classes this touches. Likely classes are 3 (disposal mid-flight), 9, 11 and 12, and
  probably a new class: "a cached effect outlives its layer".
- Write the tests in gui at the compositor or Scenario level, and show they fail first.
- Extend the presence and paint generator so that seeded open and close sequences check every frame against a cold
  rebuild. That includes compositor-only frames.
- Then fix it in gui. You may also file an issue against a shadcn overlay style, but the fix belongs in gui.
- After the fix, the app probe must show a monotonic fade and no ghost frames for all three modals. Replace the probe
  with a real assertion in gui, and delete `probe_modal_frames` from the app tests.

**Run**
- The touched gui tests, plain and with `GUI_COLD_CHECK=1`.
- The overlay, dialog and sheet shadcn tests.
- A vega verdict on the dialog, sheet, alert-dialog, command and drawer pages, on `VERDICT_PORT=5320`.
- `python3 tools/score.py --measure`, which must exit 0.
- `tools/check.sh`.

Three STY-FRAME tasks have uncommitted edits in `crates/shadcn/src`. Don't touch those files. Edit only with the
Edit/Write tools, and don't commit.
