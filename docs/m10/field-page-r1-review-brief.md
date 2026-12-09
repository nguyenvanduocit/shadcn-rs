You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs, a Rust GPU GUI library (crates gui ← primitives ← shadcn). The working tree is uncommitted. Port lane: one review, cap 2.

STRICTLY READ-ONLY, with one exception for a repro test (below). Do not edit any other file, change git state, run cargo clean, or create extra target dirs. Prefix every cargo command with SHADCN_RS_AGENT=REVIEW-PAGE-<your tag>. FIELD-ATTR is editing crates/gui right now. If the build breaks there, wait and retry. A failure in crates/gui is not this round's.

Known and not this round's (do not report):
- docs/api/gui.txt is stale (issue 873).
- `flow_content::reader_keeps_position_while_reply_grows_then_returns_to_tail` fails, and the slice/command bindings rose. Both come from FIELD-ATTR's uncommitted gui changes and are being fixed there.

EVIDENCE. Every IMPORTANT finding needs:
- a code path (file:line per step);
- a repro test given in full;
- a run of it with the output pasted.

You may create ONE file `crates/shadcn/tests/repro_<your-tag>.rs`, run only that target, paste the output, and DELETE it before you finish. A finding without a repro is at most PLAUSIBLE.

SCOPE. FIELD-PAGE covers ADR-0051 §3.6 and decision D315 in docs/decisions.tsv (read it). Tabs (crates/primitives/src/tabs.rs) and Sidebar (crates/shadcn/src/sidebar.rs) claim the window's automatic page through `gui::profile::auto_page()`. The label rules:
- Tabs: the selected value when it is `&'static str`; otherwise the active panel's `page_site()`.
- Sidebar: the active button's `named(..)`; otherwise its site.
- Trigger text is never used.

The precedence rules:
- An explicit `gui::profile::page()` wins.
- Otherwise the outermost live claim wins.
- The claim is released when the component unmounts.

Rank a finding IMPORTANT only if it breaks app behaviour or data inside that scope. Examples:
- the wrong page in field records;
- a claim that leaks after unmount;
- user text (trigger text, content) leaking into the page name;
- a changed tabs or sidebar behaviour;
- per-row work, a remount, or added setups, unmounts or bindings (D116);
- styling in primitives.

Everything else is NIT or OUT-OF-SCOPE.

Checklist: the component standard C1–C10 in docs/release-standard.md, as far as tabs and sidebar are touched.

Review FIELD-PAGE round 1. Files: crates/primitives/src/tabs.rs, crates/shadcn/src/sidebar.rs, crates/shadcn/tests/field_page.rs (new). See `git diff` on them.

Claims:
1. `Tabs::new` claims the page and releases it when the root's scope ends. A `&'static str` value names it. No value clears the label. Other value types are labelled by the panel's `page_site()`, taken at panel setup (for keep_mounted panels, set when the panel is selected).
2. `sidebar_provider` claims the page through `claim_page()`. The active menu button names it with `named(..)`, else with `page_site()`. Buttons with no `active` prop get no effect.
3. The tests in field_page.rs pass plain and with GUI_COLD_CHECK=1: switching_tabs_changes_the_page, a_value_that_is_not_a_name_is_labelled_by_the_panel_site, nested_tabs_do_not_override_the_outer_one, an_explicit_page_wins, unmounting_the_tabs_clears_the_page, the_active_sidebar_button_names_the_page.
4. Clippy is clean, and edgescan shows 0 violations in these files.

Also check:
- whether the tests would still pass with the claim removed;
- that field_page.rs (edited once with sed) is correct.

You may run: `cargo test -p shadcn --test field_page` (plain and with GUI_COLD_CHECK=1), the tabs and sidebar tests filtered by name, and your repro target.

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope, with code path, repro and output for each important one. Confirm the repro file is deleted. Be concise.
