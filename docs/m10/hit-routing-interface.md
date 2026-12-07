# Hit routing interface between the scroll agent (gesture/latch/replay) and the clip agent (hit from the presented frame)

Owners:
- Clip agent owns ONE function answering "which node does this device point hit in the presented frame P" — coverage through P's sampling chains and P's clip geometry (half-pixel rule). Shape (agree names in code; keep this contract):
  `fn hit_in(presented: &Presented, point: DevicePoint, accept: impl Fn(NodeKey) -> bool) -> Option<NodeKey>`
  — innermost-out over candidates; `accept` filters (e.g. "scrolls along this axis and can move"). Click, devtools pick and the wheel's first target all call it. No other coverage code anywhere.
- Scroll agent owns the Gesture object: at gesture begin it calls hit_in on the presented frame the input was stamped against, with accept = "a valid ancestor scroller for this axis/direction" (chaining), and latches the result; later events follow the latch and never call hit_in. Replay records the presented-frame id with each input so routing is reproducible.
- Presented carries: frame id, sampling chains, clip geometry needed by hit_in. Published at presentation (clip agent). The scroll agent stamps each input with the presented frame id current when it arrived.

Integration test (shared scene, both agents use the same fixture, put it in crates/gui/tests/ as `presented_routing.rs`; clip agent creates the scene builder, scroll agent adds gesture cases):
- Two scrollers, a scaled filtered layer with a fractional clip. Present A; commit B changing the target under the pointer; input before B is presented → click, devtools and the first wheel all pick A's target (checked against readback of A); later wheels follow the latch; live run and replay agree.
