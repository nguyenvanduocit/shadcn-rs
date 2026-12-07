You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library; crates gui ← primitives ← shadcn), branch m10-style. The change under review is commit 964ba97 (`git show 964ba97`), plus ADR docs/adr/0029-one-crate-holds-the-os-display-boundary.md.

STRICTLY READ-ONLY. Do not edit files, change git state, run cargo clean, or create extra target dirs. Disk is tight; build only what you need. Other agents are editing now: crates/gui/src/layout/patch.rs and V2 cold-check test files, crates/gui/src/gpu/* (shader check fixes). If the build breaks briefly, wait and retry.

SCOPE. Task D1 (plan docs/plan-2026-11-21.md row D1 near line 985): ADR-0029 and one OS boundary crate holding all OS unsafe: vsync/presentation feedback, display topology and hot-plug, per-display colour space and HDR headroom, VRR range; safe API; per-display events with output id; timestamps labelled predicted / presented / synthesized; unsafe per site with undocumented_unsafe_blocks and multiple_unsafe_ops_per_block at deny; gui keeps forbid(unsafe_code). Acceptance: tests on macOS; CI Linux. Rank IMPORTANT only real bugs (soundness above all), real performance problems, or ADR claims the code contradicts, inside that scope. Out-of-scope: one line each. Minor: NIT. Verdict PASS when no IMPORTANT.

CLASS. Tag each finding systemic / architectural / long-term / minor; root cause in one line for systemic/architectural.

Review D1 round 2 (fix round after round 1; base 964ba97, fixes uncommitted on top — review `git diff` of the D1 files). Round-1 decisions: /tmp/m10/d1-fix-r1.md (items 1–9); check each was applied correctly and introduced no new bug. Unsafe sites changed: now 11 blocks + 1 declaration (2 new in x11.rs adopting the toolkit's XCB connection) — review every unsafe site again. Files (also docs/adr/0029, Cargo.lock x11-dl): crates/gui-display/** (Cargo.toml, src/{lib,ticks,gamut,edid,macos,x11}.rs, tests/{live,sites}.rs), crates/gui/Cargo.toml, crates/gui/src/{clock,window}.rs, crates/gui/src/compositor/thread.rs, docs/adr/0029, docs/adr/README.md, AGENTS.md.

Round-1 fix claims: NSScreenNumber id, macOS 11 minimum, macOS-12 reads behind available!, sites.rs Apple call/version table; ticks return ticks::Asked collected under FEEDS and sent after release; Source::start fallible, stop checked via CVDisplayLinkIsRunning, refused stop retried in Backend::tidy; thread_local link table touched only with MainThreadMarker, native_links_made() public counter, live.rs asserts 1 link across 2 readers and 3 reconnects; failed probe keeps last snapshot and retries; X11 requires RandR 1.3, reports mirrored outputs, adopts the toolkit's connection (XGetXCBConnection via x11-dl, never closed), picks window root's screen, separate $DISPLAY listener only if setup matches; connect takes &Arc<W>; thread::Timing struct holds vsync/ticks/generation/reserved/blank/granted_for, rebuilt on Output; ticks carry generation; synthesized timer re-reads interval; sites.rs counts expect lifts, rejects #![..]; follow polls first. X11 tests compile but never ran.
Original claims:
1. Displays owned by one thread; poll() returns Added/Removed/Changed{output, was}; Output has session id, stable key, refresh interval, VRR range, gamut, headroom. Ticks readable from any thread; every time is Stamp::{Predicted, Presented, Synthesized}. Displays::scripted for tests.
2. macOS: NSScreen outputs/range/ICC gamut/EDR headroom; screen-parameters notification; one CVDisplayLink per display, never released, callback context is a number not a pointer (GPUI failure modes). 9 unsafe blocks + 1 unsafe extern, all in macos.rs, count pinned by tests/sites.rs.
3. X11: RandR + EDID over its own connection, safe Rust, no vsync ticks (never run against a server).
4. gui: platform thread owns Displays, polls on UserEvent::Display; `follow` replaces `retold`; ToRender::Output{interval, ticks}; render thread wants ticks while drawing, not asleep; Vsync::ticked/moved; blocked acquires stay out of the phase while ticks are fresh; fixed Vsync::next_after when the phase is ahead of the asked time.
5. Tests: clock a_display_tick_is_the_phase_and_a_synthesized_one_never_is, while_the_display_ticks_blocked_acquires_do_not_move_the_phase, thread an_outputs_ticks_are_the_phase_of_its_frames_and_unwanted_while_the_thread_sleeps (revert-proved); a_tick_sets_the_interval_within_what_the_monitor_reports, window an_os_display_event_reaches_the_render_threads_vsync, the_render_thread_is_told_the_display_interval_only_when_it_changed (not revert-proved); 30 unit + 3 site tests + live.rs.
Admitted: nothing produces Presented yet; no Wayland/Windows backend; X11 never run; ProMotion/hot-plug only scripted; gui does not use colour/headroom/VRR yet; CVDisplayLink deprecated since macOS 15 (ADR says why); Chromium points from memory.

Look for:
- Soundness of every unsafe block in macos.rs: lifetimes, threads the callback runs on, ObjC object ownership/retain, the never-released link (leak bound per display? hot-plug churn?), callback after Displays drop, Send/Sync claims.
- Ticks across threads: data races, ordering, memory growth; stale ticks after a display is removed or a window moves display.
- clock.rs phase logic: the next_after fix, mixing predicted vs synthesized stamps, behaviour when ticks stop (sleep, occlusion), regressions in the frame-timing work committed in 269f8cd.
- Does the ADR claim anything the code does not do? Is the lint configuration actually enforced (crate-level deny, workspace lints)?
- Whether tests prove their claims.

You may run: cargo test -p gui-display; cargo test -p gui --lib -- clock:: compositor:: window::; cargo clippy -p gui-display --all-targets -- -D warnings.

Final answer: verdict PASS or FAIL, findings ranked important / nit / out-of-scope with class, file:line and a concrete failure scenario. Be concise.

