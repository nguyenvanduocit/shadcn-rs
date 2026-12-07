# Disk Cleaner presentation

The two original macOS traces have 49 and 122 presses and an equal number
of releases. In the first trace, a run of 26 presses from 10.025 s to
14.625 s stays within 8 px of the preceding press and has gaps below
650 ms. Every release in that run has a commit and draw before the next
press. The first 17 draws in the run follow release by a median of
0.172 ms and all finish before their predicted display times. The
spinner trace has 107 presses and a longest run of two under the same
rule. These are input and compositor observations. The `seen` stamp
comes from the compositor's predicted timeline.

With the spinner disabled, the user reported a stale App Cache tab on
the instrumented build. The same session records surface submissions
after sidebar clicks, interspersed with unchanged frames. The
`submitted` observation records the call to wgpu. Metal's presentation
of that drawable still needs to be verified.

In `diskcleaner-present-probe.log`, the release at 42.201 s at
(87.375, 142.6875) is followed by submission 597 at 42.204 s. The
release at 42.401 s at the same point draws frame 599 without a
submission. The trace records no pending surface submission.

The current renderer can acquire a drawable for a frame with no damage
and keep it indefinitely for the next change
(`crates/gui/src/gpu/mod.rs`, `Window`). The Metal backend acquires with
`CAMetalLayer.nextDrawable` and schedules presentation through
`MTLCommandBuffer.presentDrawable`. Apple recommends minimizing the
time between acquisition and use. The candidate experiment releases an
unused macOS drawable at the end of a frame. Vulkan retains its acquire
behavior because discarding there leaves the swapchain image acquired.
Zed releases an unused display-link drawable at the end of the callback
and takes a drawable in detached mode only when drawing
(`references/zed/crates/gpui_apple/src/metal_renderer.rs:425-447,504-547`).

The user confirmed the stale tab no longer reproduced on the build
with frame-scoped drawables and the spinner disabled. Disk Cleaner's
source no longer mounts the workaround spinner after navigation,
filter, or checkbox changes.

The GUI drawable, pacing, retry, log, and replay tests passed. The
drawable and replay tests also passed with `GUI_COLD_CHECK=1`. The final
Disk Cleaner sources passed `cargo check --release --locked`.

[Metal drawables guidance](https://developer.apple.com/library/archive/documentation/3DDrawing/Conceptual/MTLBestPracticesGuide/Drawables.html)
