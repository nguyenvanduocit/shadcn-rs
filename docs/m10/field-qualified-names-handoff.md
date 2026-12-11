# FIELD-QUALIFIED-NAMES handoff (issue 118, engine lane, cap 3, size S)

## The finding (2026-11-30, from FIELD-REC)
Field incident paths and ADR-0051 op sites name the innermost three owning components from the reactive owner
chain. The shared component mount supplies short or explicitly given labels, not qualified type names. So two
component types with the same name in different modules can merge into one site when their other signature fields
also match. Field data would then rank two different components as one.

The issue was re-homed to "re-check the owner chain after K8". Check first whether it still reproduces at HEAD:
- Where does a component's name come from now? See `crates/gui/src/component.rs`, `component/`, and the site interning
  in `crates/gui/src/profile/` (ADR-0051 §3, "site").
- Does a run-once component still take a short label?

## Goal
Two different component types never share one field site or incident path, whatever their labels. The wire stays
small:
- intern a qualified name once per session (as sites are interned now); no per-frame string;
- do not raise the D300 telemetry on-minus-off allocations;
- the release interning budget stays as ADR-0051 states.

## Steps
1. **Red test first.** Two components with the same short name in two modules (a test module with two submodules).
   Mount both and record a field minute or incident. Assert they come out as two sites or paths. Show it failing at
   HEAD, or show it passes at HEAD and close 118 with that evidence.
2. **Fix at the owner.** The owner is where the component's identity is taken, for example `std::any::type_name` of
   the setup or the component fn captured once at mount. An explicit label stays as the display name, and the
   qualified name is the identity.
   - If this changes the wire format, bump the version as D389 did with RULES_VERSION, and update
     `tools/field.py` / `tools/field_profile.py` and the fixtures.
   - Ask main before changing a public API.
3. **Failure classes.** Run the class tests for what the change touches. Collision/identity is class 46,
   "flattened identity collision" (see `docs/failure-classes.md`).
   - Seeded generator: the field/profile generator (if one exists) gets a case with colliding short names, and a
     broken variant that keys by short name is caught.
4. **Tests.** Run filtered tests only, plain and with `GUI_COLD_CHECK=1`. Run `field_obs_measure` and its ignored
   measure alone: field_alloc must stay 0. Finish with `tools/check.sh <paths>`.

## Rules
- Engine lane, cap 3: red first; a Codex + Claude review follows.
- Edit/Write only. No git writes, no /tmp.
- Prefix cargo with `SHADCN_RS_AGENT=FIELD-QUALIFIED-NAMES`.
- Do not touch L2-COUNTS-C's paths (under review): `crates/gui/src/layout/engine/{flex,sizing,mod,stack}.rs`,
  `layout/boxstyle.rs`, `tests/typed_layout.rs`.

## Results
(engineer appends here)

### r1 (engineer, 2026-12-12)

**Still reproduced at HEAD.** The red test `profile::wire::tests::class8_two_component_types_of_one_short_name_are_two_sites`
saw `[(app, 1), (app>card, 2)]`: `alpha::card` and `beta::card` were one site. The red test
`field::tests::class8_two_component_types_of_one_short_name_sign_apart` gave both incidents the same signature
(6535108525992898959). Cause: `component.rs` `mount_site` interned `c.name`, which is the label or
`short_name::<F>()`. The field recorder's owner map stored the same name.

**Fix at the owner (where identity is taken).**
- `ComponentElement` now carries `ty` (`type_name::<F>()`; a control's own name) and `label` (`Some` only from
  `.named()`). `name` stays the debug display name.
- `mount_site_as(parent, ty, label)` interns through `profile::wire::intern_component` → `Sites::intern_as`.
- A segment is `canonical(ty)`: generic arguments are dropped, and a qualified self is written as its type, so a
  segment holds no `<` or `>`. A labelled segment is `label@canonical(ty)`.
- A plain type is its own `&'static str`, with no lookup. A labelled or generic pair is made once per session in
  `Sites::segments`, leaked as every site name is `&'static`, and only below `MAX_SITES` (class 13 holds).
- `app_body()` keeps the root segment `app`.
- Field recorder: `field::name_owner(owner, name, ty)` runs before setup and keeps `Owner { name, kind }`, where
  `kind` is the FNV of `canonical(ty)`. It is hashed from `canonical_pieces` with no allocation at a mount.
  `Context` gains one `kinds: u64`, the owners' kinds folded together. An incident line still prints the names,
  and the signature adds `kinds` when it is nonzero.
  - An earlier draft kept a type per component slot. That grew `engine::turn::Failed` (which carries a `Context`)
    to 152 bytes, so clippy `result_large_err` failed on `turn.rs` and `binding.rs`. One word keeps it under the
    limit, and `engine/` stays untouched.
- No public API change. The wire shape is unchanged (`[id, parent, name]`), so there is no version bump. Only the
  text of a component's name changed, so no series mixes two meanings.

**Tests (all plain and `GUI_COLD_CHECK=1`).**
| class | test | red at HEAD |
|---|---|---|
| 8 (identity: kind flattened to the short name) | `class8_two_component_types_of_one_short_name_are_two_sites` | yes |
| 8 | `field::tests::class8_two_component_types_of_one_short_name_sign_apart` | yes |
| 8 | `class8_labels_split_one_functions_components_and_rows_share_a_site` | guards that labels stay in identity and rows share a site |
| 8 | `class8_a_segment_is_its_types_code_path` (canonical cases, generic instances are one site) | new code |
| 8, generator | `class8_seeded_sites_are_what_the_code_declares` (48 seeds: same short name in 3 modules, labels, generic `u8`/`u16`; the referee judges site equality against the declared (module, label) paths, read from what each setup's `wire::site()` stamped) | — |
| 8, broken variant | `class8_the_site_referee_catches_sites_keyed_by_short_name` (`key_sites_by_short_name`, the HEAD rule): caught on 28 of 48 seeds | — |

The handoff's "class 46, flattened identity collision" does not exist: class 46 is the frame-counted age class.
This change belongs to class 8 (a node keeps its identity only if its key, kind and parent all match), so no new
class was added. Skipped classes: 1 (no new unwinding path), 3 (ids are still never reused, unchanged), 13
(covered: a new pair past the bound folds before naming anything, and `class13_site_overflow_allocates_nothing` passes).

Six existing assertions read labels as whole segments (`ends_with("Watcher")`). They now use `site_labelled(site, label)`.

**Runs.** profile:: and field:: 219/219, plain and cold. field_incidents 5/5 (the signature still survives a line
shift; the line text still shows `"ProbeInner" "ProbeOuter"`). field_log 6/6. field_obs_measure 6/6, and its
ignored release measure gives field_alloc 0 in all five cases (steady_idle, scroll_one_row, keystroke, scroll_10k,
app_data) with the same counts. gui-telemetry `measure::` 6/6 release: Idle 89,174 and Scrolling 386,361 are
unchanged, and AppData goes 469,082 → 469,628 B/min (+546, names only, within the cap). `tools/field.py
selftest-obs` 157/157.

`tools/check.sh` on the merge paths: PASS (after the build volume was freed). Issue 118 resolved as fixed.

**Filed** (#1028 intake, #1029 devtools audit, #1030 same-function closures).
- The intake tests `no_wakeups_while_idle` and `a_slow_intake_accepts_the_closing_group_once_after_restart` fail
  at HEAD. They still fail with the short-name rule forced back, so this change is not the cause.
- `field_determinism` order audit fails at HEAD because of `devtools.rs:2665` `RandomState`.
- Residual (long-term): two unlabelled closures of one function still share a segment. `type_name` writes both as
  `fn::{{closure}}`, and a source location would break signature stability across a line shift. `.named()`
  separates them today.

## Round 2 results (D392, D393; review r1 findings 1–7)

**What changed.** r1's canonical text is gone. A site is keyed by `site::Key`, never by text:
- `Key::Body`: TypeId, fn address (an `Any` downcast to `fn() -> E`, no unsafe; else 0), `&'static Location` of the
  constructor call, label.
- `Key::Engine(name)`: controls, engine sites and the app root.

`Sites` indexes `(parent, Key)` in the D392 order: unknown or absorbing parent folds, then known key, then cap,
then push. A new body site gets its `ord` among bodies under its parent that share type name, label and call site.

Each site carries `gui::profile::SiteName` (Copy, `#[non_exhaustive]`, private parts) with `name()`, `kind()`,
`code()` and `at()`. `NameDelta::Site.name` is a `SiteName`.

The field recorder keeps one `Owner { name, what, kind }` per owner. Its kind is hashed lazily by
`site::kind_of`, the same function as `SiteName::kind`. `Context` stays one `u64`.

gui-telemetry:
- Sites rows are `[id, parent, name, kind, code, at]`, `telemetry_version` 4.
- Perf signatures hash the top site's path of kinds, `RULES_VERSION` 4.
- `Names::kind_path` added.

Python:
- `Keyed` text compares by code path. `Names.path`, `site` and `why` return it, so `aggregate_stacks`, findings
  and `merge_samples` key on codes.
- Per-row-scroll's under-the-scroller test compares code prefixes.
- `explain` prints "Bodies grouped in signatures" (kinds with more than one code).
- v3 rows still read.

Fixtures regenerated (v4 rows, `RULES_VERSION` 4, gesture signature with 8 zero kind bytes). READMEs (fixtures
names section, gui-telemetry wire) and ADR-0051 §3.1, §4.4 and §5 updated. `short_type_name` drops trailing
generic arguments for display (`item<u8>` shows `item`).

**Notes main asked for.**
- `window/decoration.rs` (claimed for r2): the app root is built by the crate-private
  `once::engine_component(body, "app")`, and so is the decoration's content. User bodies go through the public
  `once::component`, which always makes a `Key::Body`. No public path reaches `engine_component`.
- Test-only constructors (main approved): `SiteName::testing_engine` and `SiteName::testing_body` are
  `#[cfg(any(test, feature = "testing"))] #[doc(hidden)]`. gui-telemetry's spill and row tests use them. The
  default-feature API snapshot does not list them.
- The `E: 'static` bound (D393) broke 4 callers, each fixed with `.into_element()` inside the closure and no
  public signature change:
  - `crates/shadcn/src/message_scroller.rs:926`
  - `crates/chatcn/src/theme.rs:554`
  - `crates/chatcn/tests/it/support/mod.rs:51`
  - `crates/chatcn/tests/it/agents.rs:419`

  `cargo check --workspace --all-targets --all-features` is clean after these fixes.
- Generic-edge scan: `component` erases the body to `&dyn Any` once and hands it to `fn_address::<E>`, a helper
  per E, never per body type.

**Class → test (red-first evidence: r1 reviewers' repros in review-field-qualified-names-r1-*.md, all run at r1)**

| class / finding | test |
|---|---|
| 8, findings 1, 5, 6, 7, issue 1030 | `profile::wire::tests::class8_bodies_that_share_a_name_are_apart` (two traits, `W<u8>`/`W<u16>`, `Field<bool>`/`Field<String>`, fn-pointer table in a loop, sibling closures, `'>'` const char, a macro expansion, labels with `>`, `@`, NUL and a 400-byte label) |
| 8, D392 §2 | `class8_one_call_site_orders_its_bodies` (macro pair and fn-pointer table: one call site, ords 0 and 1) |
| 8 | `class8_one_body_under_one_parent_is_one_site` (generic splits per instantiation, label counts, twice mounted = one site, count 2) |
| 8 (kept) | `class8_two_component_types_of_one_short_name_are_two_sites`, `class8_labels_split_one_functions_components_and_rows_share_a_site` |
| 8, generator | `class8_seeded_sites_are_what_the_code_declares`. 48 seeds over 16 body kinds in twins, the macro pair and the fn-pointer leaves included, with odd labels. The referee checks that logged instances share a site iff their declared paths match. Each parent has as many child sites as the distinct identities declared under it, and no two of those children share a SiteName. A remount past a cap lowered to the named count finds every site again. |
| 8, broken variants | `class8_the_site_referee_catches_each_broken_interner`, caught on: text keys 44/48, r1's canonical text 41/48, no ord 23/48, cap first 48/48 |
| 13, finding 3 | `profile::tests::class13_a_known_body_past_the_cap_is_itself_and_allocates_nothing` (0 allocations below and past the cap, the new key folds, CapFirst caught) |
| 13, finding 4 | `class13_dropped_sessions_leave_the_heap_where_it_started` (1,000 sessions × 10 bodies, least growth of 8 trials < half r1's leak) |
| 26, D393 | `field::tests::an_owners_kind_is_its_site_names_kind` |
| 8, signatures | `field::tests::class8_trait_and_per_argument_impls_sign_apart`, `class8_sibling_closures_group_unless_labelled`, `class8_two_component_types_of_one_short_name_sign_apart` (kept) |
| signature stability | `field_incidents::panic_signature_survives_a_line_shift` (the component call itself moves line) |
| display | `profile::tests::a_body_shows_its_short_type_name` |
| wire | gui-telemetry `window::tests::a_sites_row_carries_the_kind_the_code_and_the_call_site`, `a_perf_signature_parts_bodies_of_one_name_and_survives_a_line_shift`, `a_large_names_delta_spills_into_further_logs` (site rows, engine and body); intake `the_investigator_reads_what_the_sender_sent` (v4, 6-column rows) |
| finding 2 (Python) | `selftest-obs` `names_collide_checks`. Sites printed alike stay apart: joined by `>`, clipped, one short name, one loop. Also flame stacks, bodies grouped in signatures, and a v3 row. |

Skipped: 1 (no new unwinding path), 3 (ids are still never reused; class3 test kept, passes).

**Runs (r2, after the last edit).**
- gui lib `profile:: field::` 227/227, plain and cold.
- `field_incidents` 5/5, plain and cold.
- `field_obs_measure` 6/6, plain and cold. The ignored release measure gives field_alloc 0 in all five cases.
- `field_log` 6/6 plain. Cold has 1 failure, which is pre-existing: field on adds 2 allocations per frame
  under the cold check. The counts stay identical with owner naming and `context()` disabled. Filed #1035.
- shadcn `field_page` 10/10, plain and cold.
- gui-telemetry lib `window:: incidents:: rum:: worker:: encode::` 51/51 cold. Plain has 1 failure: a flake in
  `worker::conserve::field_send_c_rejected_group_isolated`, which passes 3/3 alone. Filed #1036.
- gui-telemetry `measure::` 6/6, release, plain and cold. Idle went from 89,174 to 89,948 B/min, Scrolling from
  386,361 to 387,651, and AppData from 469,082 to 471,356. The rise is the longer site rows, all within the cap.
- gui-telemetry `--test intake`: 14/17 pass, and the investigator test passes. `no_wakeups_while_idle` and
  `a_slow_intake…` fail, which is the existing issue #1028. `requests_stay_under_five_megabytes…` hit the same
  20 s wait under load and passes alone.
- `selftest-obs` 162/162.
- `tools/check.sh` on the merge paths: PASS.

Issue 1030 resolved as fixed. Issue 118 was already fixed. #1032 (page_matches) is FIELD-OBS's: with r2 a
labelled page's last segment is its label again, so it may be closable.

## r3 (D395, last round)

**What changed.**
- Key `(parent, TypeId::of::<F>(), &'static Location, label)`. `fn_address`, `addr`, the `E: 'static` bound and
  `engine_component` are deleted; gui's two roots are `once::component(..).named(..).app_body()` again
  (`window/decoration.rs` is back to HEAD, so it leaves the merge paths). The four caller `.into_element()` fixes
  stay. `docs/api/gui.txt`: the four `E: 'static` lines are gone; `testing_body` is not in it.
- `code_of` = FNV-1a over the TypeId (through `Hash` into the FNV hasher), the label, the scrubbed file, line and col.
  `kind_of(ty, label, file)` = FNV-1a over the verbatim type name, the label and the scrubbed file, no line; the
  field recorder's owners carry the file too (`What::Body.file`). No `ord` anywhere (key, wire, code, map).
- `field::scrubbed_segments` (allocation-free) is the one scrub; `signature_path` joins it.
- `Sites::intern_as`: unknown or absorbing parent folds; raw-key hit (also past the cap); else `by_code` (cold):
  a `(parent, code)` hit aliases the raw key below the cap; past the cap a new code folds; else a new site.
- `once::component`'s doc and ADR-0051 §3.1 state the run-time-body limit with `.named()` as the remedy.
  Failure class 47 is in `docs/failure-classes.md`.
- `SiteName::testing_body(type_id, ty, label, at)` (still `#[cfg(any(test, feature = "testing"))] #[doc(hidden)]`).
- Fixtures: `make.py`'s code and kind follow D395's shape (no ord; kind takes the file); regenerated.

**Class → test.**

| class / finding | test |
|---|---|
| 47, r2 finding 1 | `profile::wire::tests::class47_a_bodys_code_is_the_same_in_every_session`: fresh sessions (new threads) in orders [A,B], [B,A], [A], [B] for a macro pair, sibling closures and two TypeIds at one call site; one code per body, two bodies two codes. `Broken::FirstMountOrder` (r2's rule) and `Broken::NoTypeId` are caught. |
| D395 §5, r2 findings 3, 4 | `class8_a_body_chosen_at_run_time_is_one_site_unless_named`: a fn-pointer table and a `Box<fn() -> Element>` table at one call site are one site, one code in both orders; `.named()` gives two codes, the same in both orders. |
| D395 §3–4, r2 finding 2 | `class8_two_spellings_of_one_file_are_one_site`: `scrub_twin.rs` included by a relative and an absolute path (two raw `Location` files, one scrubbed path) is one site, count 2; `Broken::NoAlias` gives 2 sites. An unlabelled fn-pointer body in `scrub_twin.rs` and in `tests.rs` shows one name and one type and has two kinds. |
| 8 | `class8_one_macro_expansions_bodies_are_two_sites_of_one_call_site` (replaces `class8_one_call_site_orders_its_bodies`); `class8_bodies_that_share_a_name_are_apart` (the fn-pointer case moved to the run-time-body test) |
| 8 + 47, generator | `class8_seeded_sites_are_what_the_code_declares`: 48 seeds, 20 body kinds (adds the boxed table and the scrub twins; run-time bodies and twins merge as declared by `ident`), each seed in 2–3 fresh sessions with shuffled mount orders and a constant frame label. Within a session: logged instances share a site iff their declared paths match; child-site count = distinct declared identities; a parent's child sites and codes are one to one; the remount past a lowered cap finds every site. Across sessions: each instance has one code path. |
| broken variants | `class8_the_site_referee_catches_each_broken_interner`: first-mount order 7/48, no alias 6/48, no TypeId 21/48, text keys 34/48, r1's canonical text 29/48, cap first 48/48 |
| 13 | `profile::tests::class13_a_known_body_past_the_cap_is_itself_and_allocates_nothing` (0 allocations; CapFirst caught); new `class13_a_new_site_allocates_only_its_tables_growth` (code_of, kind_of and the scrub 0 allocations; a new site that fits its tables 0); `class13_dropped_sessions_leave_the_heap_where_it_started` |
| 26 | `field::tests::an_owners_kind_is_its_site_names_kind` (owner kind = site kind with the file) |
| wire | gui-telemetry `window::tests::a_sites_row_carries_the_kind_the_code_and_the_call_site` (two TypeIds at one call site are two codes, two lines of one file one kind), `a_perf_signature_parts_bodies_of_one_name_and_survives_a_line_shift`, `a_large_names_delta_spills_into_further_logs` |
| 47 (Python) | `selftest-obs` `names_collide_checks`: two sessions that numbered a router's two pages in swapped orders aggregate to one row per page ([2, 10]); with paths keyed by site number the check fails ([6, 6], run with a patched `Names.site`). |

Red evidence: the r2 rule lives on as `Broken::FirstMountOrder` and scrub drift as `Broken::NoAlias`; both tests
and the generator fail on them. Skipped classes: 1 (no new unwinding path), 3 (ids never reused; the class3 test
passes).

**Runs (r3, after the last edit).**
- gui lib `profile:: field::` 231/231, plain and cold.
- `field_incidents` 5/5 and `field_obs_measure` 6/6, plain and cold; the ignored release measure gives field_alloc
  0 in all five cases.
- shadcn `field_page` 10/10, plain and cold.
- gui-telemetry lib `window:: incidents::` 14/14, plain and cold; `measure::` 6/6 release, plain and cold, bytes
  unchanged from r2 (Idle 89,948, Scrolling 387,651, AppData 471,356 B/min).
- gui-telemetry `--test intake` 14/17; the investigator test passes. `no_wakeups_while_idle` and `a_slow_intake…`
  are #1028; a third test times out under load (load 6) and changes between runs (`the_spool_survives_a_restart`,
  then `requests_stay_under_five_megabytes…`). The spool test passes alone 3/3.
- `selftest-obs` 163/163.
- `cargo check --workspace --all-targets --all-features`: clean (only the pre-existing shadcn `dhat` warning).
- `tools/check.sh` on the merge paths: PASS.
