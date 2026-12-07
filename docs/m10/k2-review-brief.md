You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library; crates gui ← primitives ← shadcn), uncommitted working tree on branch m10-style.

STRICTLY READ-ONLY. Do not edit files, change git state, run cargo clean, or create extra target dirs. Disk is tight, so build only what you need. Other agents are editing these right now: crates/gui/src/list/* and layout/engine/cache.rs (list bugs), crates/gui/src/gpu/* (shader check), a new OS boundary crate plus small edits in clock.rs/window.rs/app.rs, and the V2 cold-check files (gui/src/testing.rs, reactive/tests.rs, gui/tests/*_alloc.rs, interaction.rs, seeded.rs, cold_focus_within.rs, ci.yml, stress main.rs, primitives/tests/laid_out_alloc.rs). If the build breaks briefly, wait and retry. Failures in those areas are not this round's. Known pre-existing failure: tests/cold_focus_within.rs (cold-frame focus_within bug in patch.rs — not K2's, unless K2 made it worse).

SCOPE. Task K2 (plan docs/plan-2026-11-21.md row K2, section "Sắp xếp lại ngày 2026-11-23"; builds on K1 commit acffa19 "one allocation per bound-setter definition"): enum binding sources — a bound setter can be driven by hover/interaction flags, a signal, or a generic signal Group, with no tracker per mount and a write running only the mounts that read it. Group is generic in gui; shadcn uses it for the theme; `Tone` stays in shadcn; arbitrary closures reading the theme still work. Acceptance: count trackers held after mount and runs after one write. Rank IMPORTANT only real bugs or real performance/allocation problems inside that scope. Report real problems outside the scope as OUT-OF-SCOPE, one line each. Minor issues are NIT. Verdict PASS when there are no IMPORTANT findings.

CLASS. Tag every finding: systemic / architectural / long-term / minor. For systemic or architectural ones, name the root cause in one line.

Review K2 round 1 (first review). Files (see `git diff` and untracked): gui src/value.rs, src/value/source.rs (new), src/interact.rs, src/reactive/signal.rs, src/layout/{binding,patch,mod,tests}.rs, tests/sources.rs (new); shadcn src/theme/handle.rs, src/button.rs, src/focus.rs, tests/theme_groups.rs (new). Note layout/mod.rs and layout/tests.rs also had L0 changes already committed in a7643a1; only the uncommitted diff is K2's.

Claims:
1. New internal trait `Read` covers closures and sources; a definition is `BoundWrite<R, W>`; per-mount `Mount<R, W>` keeps the last value and for a source its registration (`Wait`) in the source's waiter list.
2. `BoundRun` makes a tracker only when a closure first runs; a replay tracker exists only while a parent restyle is among the writes.
3. `i.hover(rest, lit)` and `i.when(Flag::X, off, on)` cover all six flags. `NodeFlags` owns the waiter list, wakes per flag on write; now `Clone` not `Copy`. A handle read before its node is bound registers with a shared list woken at bind.
4. `signal.map(f)` or a `Signal<T>` passed to a setter: all mounts of one signal share one tracker owned by the registration, dropped with the last mount.
5. `gui::value::Group<T>`: one tracker per group, value cached and read once per change, each mount runs its own map.
6. A node hidden by a source (display: none) hands its registrations to its parent so the parent is woken to rebuild it.
7. A cold build registers nowhere and reads sources directly.
8. shadcn theme: three groups (colours with scheme, radius, shadows); ThemeHandle::bind_ink/bind_corner/bind_shadow; closures like `move || t.ink(tone)` still work. Button hover bindings and StateLook helpers focus_ring_on/dim_disabled/cursor_disabled converted to flag sources.
9. Numbers: 16 mounts → closures 16 trackers; hover 0; signal 1 shared; group 0 beyond its own. Hover frame runs exactly 2 bindings. Bench 0 SLOWER; stress unchanged.
10. Tests (each said to fail when the fix is reverted): sources.rs a_source_mount_holds_no_tracker, a_write_runs_exactly_the_mounts_that_read_it, a_group_change_runs_its_mounts_alone, hovering_runs_the_hover_mounts_alone, a_node_hidden_by_a_source_comes_back, a_source_of_a_handle_bound_later_follows_it; shadcn theme_groups.rs theme_sources_hold_no_tracker_and_wake_by_group, a_closure_reading_the_theme_still_follows_it.

Admitted limits: a source of a handle later moved to another node does not re-register until it runs for another reason; registration during a wake keeps a slot that wakes for nothing.

Look for:
- Waiter-list lifetime: leaks or unbounded growth when nodes mount/unmount repeatedly (keyed lists, show toggles); stale `Wait` after dispose; wake of a disposed node; reentrancy when a wake runs a binding that registers/unregisters.
- Correctness vs the closure path: does a source binding produce exactly the same style values and the same invalidation (layout vs paint marks) as the equivalent closure? Cold check (GUI_COLD_CHECK) parity.
- Hidden-node hand-off: parent woken correctly, registrations returned when shown again, no double registration.
- Group: cache invalidation correctness when a signal in the group changes; same-value writes; a group read inside a closure as well as by sources.
- NodeFlags Clone (was Copy): any per-frame cloning or allocation on hover paths; Rc churn on steady frames.
- Handle bound later / handle moved: is the admitted limit a real visible bug (e.g. a list row reusing a handle)?
- K1 invariants still hold: forget() on layout panic, unbind clears trackers, one allocation per definition.
- Whether each test would still pass with its fix removed.

You may run: cargo test -p gui --test sources; cargo test -p gui --lib -- layout:: value:: interact:: reactive::; GUI_COLD_CHECK=1 for those; cargo test -p shadcn --test theme_groups; cargo test -p shadcn --test callbacks.

Final answer: verdict PASS or FAIL, then findings ranked important / nit / out-of-scope, each with class, file:line and a concrete failure scenario. Be concise.

