You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library; crates gui ← primitives ← shadcn), uncommitted working tree on branch m10-style.

STRICTLY READ-ONLY. Do not edit files, change git state, run cargo clean, or create extra target dirs. Disk is tight; build only what you need. Other agents are editing now: crates/gui/src/list/*, layout/*, sum_tree.rs, app.rs, compositor/mod.rs, testing.rs, stress scenes.rs (list and focus fixes). If the build breaks briefly, wait and retry.

SCOPE. M15 "Chỗ vi phạm lint của K4a" (plan docs/plan-2026-11-21.md; ADR docs/adr/0028 section "What lands at K4a" and docs/adr/0026 on the value model): remove interior mutability held inside a `Signal` (drawer, holder Keyed, toast swallow) and route system-clock reads in primitives' date code through a gui-owned clock that is deterministic in tests and forks. Rank IMPORTANT only real bugs, behaviour changes, or a design that contradicts ADR-0026/0028 inside that scope. Out-of-scope: one line each. Minor: NIT. Verdict PASS when no IMPORTANT.

CLASS. Tag systemic / architectural / long-term / minor; root cause in one line for systemic/architectural.

Review round 1. Files (git diff): crates/gui/src/wall.rs (new), crates/gui/src/lib.rs, crates/gui/src/holder.rs, crates/gui/src/reactive/signal.rs, crates/primitives/src/{drawer,toast}.rs, crates/primitives/src/date/mod.rs, crates/primitives/tests/overlays.rs.

Claims:
1. drawer: swipe and opening are Signal<Option<Swipe>> replaced on write via take_swipe/move_swipe; nothing reads them tracked.
2. toast: swallow is Signal<bool>.
3. holder Keyed: map is Signal<HashMap<K,(V,u32)>>, work Signal<u64>; Keyed::get writes its memo during a render, so a new pub(crate) Signal::update_quiet changes the value in place, wakes nothing and skips the render-write check; safe because Keyed is only read untracked and re-asking gives the same answer.
4. gui::wall: now() -> SystemTime, pin(at), unpin(); pinned = pinned time + frame-clock advance; pin is a fork-aware engine_local. It is a new module instead of gui::clock (ADR-0028 names gui::clock) because clock.rs was being edited by another agent then.
5. date: today() and two test reads use gui::wall::now().
6. Tests: overlays the_click_a_toast_swipe_ends_with_presses_nothing_once (fails without), a_plain_click_on_a_toasts_action_presses_it, the_window_losing_focus_drops_an_opening_swipe_and_the_next_starts_fresh (fails without), gui holder a_keyed_issuer_asked_in_a_render_keeps_what_it_issued (fails without), wall a_pinned_wall_moves_only_with_the_scripted_clock, date today_is_the_day_of_the_pinned_wall_clock.

Look for:
- update_quiet: is a silent in-place signal write sound under the reactive model (ADR-0012/0026), cold check, forks (ADR-0028 fork discards), and the render-write rule? Could any tracked reader exist now or later and go stale? Is there a better owner for Keyed's memo than a Signal (e.g. a non-reactive engine_local / registry entry) that keeps fork safety without an escape hatch?
- wall: the right home (one clock API vs two modules), fork/test determinism, pin semantics across forks; does anything else in primitives/shadcn read time directly?
- drawer/toast: behaviour identical (gesture edge cases, focus loss, re-entrancy within one event)?
- Whether each test would still pass with its fix removed.

You may run: cargo test -p primitives --test overlays; cargo test -p gui --lib -- holder:: wall::; cargo test -p primitives --lib -- date; GUI_COLD_CHECK=1 for the overlays test.

Final answer: verdict PASS or FAIL, findings ranked important / nit / out-of-scope with class, file:line and a concrete failure scenario. Be concise.

