Codex clip r9 FAIL (all PoCs run, release+debug):
1 hover deadline decided at admission (compositor/mod.rs:907/913); pointer move after admission (884) not re-evaluated → B's hover silent 2 intervals. PoC enter_after_admission.
2 text hit reads live layout: point mapped via A (interact.rs:1764) but span from live line boxes (2544, layout/frame.rs:227), caret via live typography (2440/3648). PoCs delayed_span (1 vs 2), delayed_caret (3 vs 7).
3 InputState::shown serves both dispatch and cursor; delayed modifier installs A (app.rs:431), checked still B (417) → converge skipped (478) → cursor from A (interact.rs:2094). PoC delayed_modifier_rolls_cursor_back.
4 space R-tree membership decided at first pack (clip.rs:776/781/791); space leaving `always` (795) not re-added; refit (798) only updates members → unhittable. PoC recovered_space None vs Some(0).
5 refit keeps first-frame grouping (788/884/929) → warm miss 17.6 ms/1000 vs 0.109 repacked (161x). 20k spaces first 4.6 ms, fresh frame median 0.29 ms.
Nit: retention test 1177 both holders same snapshot.
