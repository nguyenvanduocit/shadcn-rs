Codex clip r12 FAIL (2 public PoCs, plain+cold):
1 (arch) textarea counts ancestor scroll twice: field record base = commit-time node.offset (paint.rs:849); content transform includes ancestor displacement (compose.rs:699/317); click mapped through moved box (shown.rs:154) then compositor/mod.rs:351 subtracts fixed base → field scroll (shown.rs:547) includes ancestor move. Fix: content displacement relative to the field box in the same presented frame. PoC ancestor_scroll_keeps_text_local 15 vs 1.
2 (systemic) panicking on_hover(true): flag set (interact.rs:1878), callback (1883) unwinds before hovered paths/chain recorded (1886/1890); retry sees equal empty chains (1749) → flag stays true. PoC hover_panics_before_bookkeeping.
Plausible: native IME rect not re-sent on compositor-only present (window.rs:582 vs 504/509); lint matcher misses frame.nodes[i].bounds.
Out: compose_alloc fixed by scroll agent's reusable snapshot buffers (attribution confirmed scroll).
