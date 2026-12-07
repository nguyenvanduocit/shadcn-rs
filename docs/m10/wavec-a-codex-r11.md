Codex scroll r11 FAIL (4 public PoCs run; full code via get_agent_activity 666dd94a):
1 (systemic) recovery drops a precise (trackpad) delta held by the gesture predictor before first tick: outbox counts step (scroll.rs:468) but predictor holds displacement (618/643); divert pulls outbox (thread.rs:567), recovery replaces compositor (678) losing it. PoC panic_before_first_trackpad_tick 5 vs 35.
2 (arch) log records drawn frame number but not its display time (thread.rs:1297/1363); replay discards timestamp (replay.rs:1274), draws with event clock (1331/1387) → fling offset 40 vs 78.79. PoC fling_frame_uses_its_display_time.
3 (arch) resize/scale not logged (window.rs:1389/642/586; header only input_log.rs:220; replay grant 1392) → click target differs. PoC hit_target_after_resize.
4 (systemic) named keys outside 38-entry table written as `other`, parsed as Unidentified (input_log.rs:934/474/721/1045). PoC redo_shortcut_survives_recording.
Plausible: fallback grant ordering gap (thread.rs:1156/1161 vs window.rs:719); GUI_INPUT_HOPS retains full history, rewrites whole file each second (window.rs:767/822/846).
