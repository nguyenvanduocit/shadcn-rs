# GUI-MOTION-END · Codex round 1

**Verdict — one IMPORTANT finding. An idle transform transition changes resting pixels under a fixed scale or rotation.**

I cold-mounted two identical 80×80 scenes at device scale 1. Each contained a 50×50 transformed group and a black 9.49×12.49 child at (12.49, 14.51) on white. One group also declared a 200 ms transform transition. I called `play_motion`, settled each scene, and compared its GPU readback before sending any input.

| Fixed transform | Changed pixels | Largest channel difference (0–255) |
|---|---:|---:|
| Scale 1.5 | 69 | 187 |
| Rotation 25° | 54 | 138 |

The temporary test `repro_codex_motion_rest::an_idle_transition_preserves_static_scaled_edges` reproduced both differences plain and with `GUI_COLD_CHECK=1`. The scale comparison had zero changed pixels against the cached pre-change GUI library `93aae6d52bd594a0`.

`MotionStyle::moves_transform` accepts the declaration at `crates/gui/src/motion.rs:215`. At line 1342 the fixed nonidentity transform sets `translating` on the first resting sample. At `crates/gui/src/paint.rs:2031` that flag enables snapping throughout the group, including the fractional child. With the transition absent, the same matrix suppresses snapping. The seeded opacity-only fixture takes a different branch. Extend the generator with an independent pair of cold mounts for both transforms and retain the zoom-to-identity endpoint check when fixing the recording policy.

## Verification

- All 29 GUI motion and presence tests passed plain and cold. A separate nested scale and translation retarget at 50 ms passed both ways, including the same-clock comparison and retirement. A shadow cast into a 32 px viewport by an offscreen group matched the corresponding crop from a 96 px viewport pixel for pixel.
- The 1536²-in-32² layer bound and both texture-reuse tests passed. The renderer replaces the cache entry per layer and evicts by age and byte budget in `gpu/frame.rs::end_layers`.
- All eight default gallery walks ran with zero ignored tests in 19.39 s plain and 17.56 s cold. The first Cargo invocation took 5 min 52 s including lock contention and compilation. I verified the four current greens directly. The historical reds at 200 ms (both dialogs), 16.667 ms (drawer), and 850.000006 ms (Sonner) are documented with pixel counts in `docs/m10/motion-check-review-codex.md` and persisted mismatch images in `target/motion-check/`. I used that historical evidence for the parent side.
- All 33 demo scores on the ten requested Vega pages matched `verdict/baseline/vega.tsv`. I also rendered each page with the current release binary and cached pre-change docs binary `56d70df8232979c1`. All ten initial resting screenshots were byte-identical. The resting regression above needs the fractional transformed fixture.

## Round 2

**PASS. Round-one finding FIXED.** I recreated the original 80×80 cold-mount comparison. Adding the idle declaration changed **0 pixels** under 1.5× scale and **0 pixels** under 25° rotation in both plain and `GUI_COLD_CHECK=1` runs. The original counts were 69 and 54.

I verified D188 with independent cold mounts and GPU readbacks. For 0.95× → 1× and 1× → 0.95×, the start matched the source byte for byte. Composing the deadline before a retirement commit matched the destination byte for byte. Reversing each direction at 100 ms of a 200 ms run preserved every byte at the reversal and returned to the original cold rest. The 1× → 1.5× transition ending at a 0.49 px Y translation also matched its cold destination at the compositor deadline.

My temporary fixture sampled every millisecond in flight, counting UI chunk recordings after each start or retarget commit. The total was zero in both modes. The registered measure also reported `MOTION-MEASURE mixed-grid: ui_recordings 0`. The cached single-recording binary `motion-end-r2-single` failed the source comparison in both modes. In the current fixture, forcing the flight chunks back into the deadline scene made the destination readback differ, confirming that the destination comparison detects a missing switch.

All 10 motion tests and 22 presence tests passed plain and cold. I ran the post-fix test executables directly because Cargo was waiting on the shared build lock. The bounded gallery gate aborted in both modes during initialization of the Shared piece `DEFAULT`, the separate GUI-PRESET issue identified by the orchestrator. I removed the temporary repro.
