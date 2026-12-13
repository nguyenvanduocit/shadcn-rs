# SELECT-OPEN-ALLOC round 2 · Codex

**PASS.** Both independent r1 repros passed on the r2 tree, plain and with `GUI_COLD_CHECK=1`.

- **Picture panic retry — FIXED.** In `recovered_picture_frame_shows_black_at_center`, the center pixel at (20, 20) started white. The picture appended a black rectangle and panicked once. The next ordinary frame showed opaque black, and the debug cold check passed. In `retry_after_picture_panic_matches_fresh_recording`, a forced resend produced one black rectangle, matching a fresh painter in both modes.
- **Family-stack reclaim — FIXED.** I ran `one_large_family_stack_is_reclaimed_after_64_normal_frames` in its own process. The warm baseline was 591,090 B. After 64 ordinary frames each, the 2,048-name and 32,768-name pulses each left 590,994 B live. Returning to one name restored the baseline exactly in both modes. The same r1 sequence had retained 1,572,768 B above baseline.
- **First-open budget — PASS.** The isolated release test `slice_select_first_open_allocations` measured 1,879 frame allocations at 1,000 options and 1,877 at 10,000, plain and with `GUI_COLD_CHECK=1`. Every case ran nine bindings, zero setups and zero unmounts.

All runs used explicit test filters and `SHADCN_RS_AGENT=SELECT-OPEN-ALLOC`. The temporary repro file was removed.
