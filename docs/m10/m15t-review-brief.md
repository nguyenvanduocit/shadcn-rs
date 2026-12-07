You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs, branch m10-style. A second reviewer from another model family reviews the same change.

STRICTLY READ-ONLY:
- Do not edit files or change git state.
- You may run narrow tests, e.g. `cargo test -p gui --lib gpu::tests` or `compositor::thread`. Never run `cargo clean`.
- Another agent is editing crates/gui/src/value.rs, layout/binding.rs and tests/binding_alloc.rs. Ignore those.

## Change: M15 frame and timing bugs 1–6
The bugs are listed in docs/plan-2026-11-21.md, section M15, and docs/review-2026-11-23.md. The implementer reports:
1. **Presents only for real damage.** A frame presents only for damage, an overlay change, or a "stale" window (configured or exposed). A held surface texture is kept for the next frame that presents. Pacing skips the acquire while a texture is held, and each frame targets a later vblank. `ToRender::Expose` is new. On Wayland, `RedrawRequested` stays the frame callback.
2. **Caret blink.** It blinks for 10 s (GTK's rule) and restarts on change or focus. It does not draw in an inactive window. Window activity reaches the painter through `Pipeline::set_window_active`. `Painter::cold` is now a method. `Animation::caret_blink` runs 8 iterations.
3. **Adapter choice.** One `adapter_options()` asks for `LowPower`, with the `WGPU_POWER_PREF` override.
4. **Display changes.** `display_may_change` → `follow_display` sends `ToRender::Interval` only when the interval changes.
5. **Vsync sampling.** `wait_vsync` returns `Option<Duration>`. Only a blocking acquire or a ticker tick is a vsync sample.
6. **Resize.** `ToRender::Resize` is removed. The surface takes its size from the scene drawn into it (`fit_surface`).

Files: crates/gui/src/{gpu/mod.rs,gpu/frame.rs,gpu/tests.rs,compositor/thread.rs,window.rs,clock.rs,paint.rs,motion.rs,app.rs,text/tests.rs}. Use `git diff` on them. Note that a3478f9 and 1010dd0 are the base commits.

## Check at least
- **Correctness on every backend and platform path.** Check Metal, Vulkan, Wayland and X11. Can a frame that should present ever be skipped? Examples: the first frame after resize, after occlusion, after a lost or outdated surface, or after an overlay hides. Can a held texture deadlock acquire or starve presentation? Can the "later vblank" rule add latency to input-driven frames?
- **Resize.** Is resizing through the scene size correct during a live drag? Can the surface size and the scene size disagree (scale factor changes, a scene that never comes)? Does the compositor's scroll path (ADR-0015) still draw at the right size?
- **Caret.** Is the cold check equal to the live frame? Is the blink timer cleaned up? Does an inactive window stop all timers? Is the 10 s rule applied in one place?
- **The window-active signal.** Is the non-signal path sound? Could the painter miss an activity change?
- **Tests.** Do they prove each fix (each was reverted to show it fails)? Is `cfg(test)` `Surface::Virtual` a faithful model, or does it hide real-surface behaviour?
- **ADRs.** Contradictions with ADR-0011, 0015 and 0016, which the implementer did not update.

Classify each finding as systemic, architectural, long-term or minor, with a root cause for the systemic and architectural ones.
Final: PASS or FAIL, then findings ranked important / nit / out-of-scope, each with file:line and a concrete failure scenario. Be concise.
