Opus r7 (scroll): FAIL 2
I1 systemic: app.rs:453 route opens caused_by before refresh(); program work (message scroller scroll_to_end on content change) laid out at input start gets the input's old stamp → pre-jump wheels survive / lww drops jump. Another stamp-leak.
I2 arch/perf: Scrolls::send (compositor/scroll.rs:987) walks all scrollers every main frame (= Codex 9).
Nits: N1 a_scroll_to_a_rows_bottom_is_one_jump assertion wrong (generation = tick); N2 merge stamp loss after 3 s stall; N3 tap skips winit's out-of-view move filter and update_modifiers; N4 stale doc input_log.rs:655; N5 leftover Touched start latch.rs:376; N6 interpolated drag stamped with later sample; N7 tap install untested.
Sound: lww, LOGICAL fork, caused_by unwind, owed memory bounded, unsafe sites 13–15, units.
