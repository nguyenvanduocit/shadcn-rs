# API round 1 report

Round 1 implements the API portion of R8. The release task owns the final R8 decision.

## Snapshot and documentation

The research is in `docs/research-2026-12-01-api.md`. Run `python3 tools/public_api.py` to compare all three crates or pass `--write` to update them. The script uses nightly-2026-09-07 and cargo-public-api 0.53.0. It includes doc-hidden exports and explicit implementations, omits compiler-expanded blanket implementations, and sorts signatures. The host target is explicit so concurrent HTML documentation builds use a different output subdirectory in the same Cargo target.

`tools/test_public_api.py` checks the repository baselines and exercises a real standalone fixture. Adding `pub fn added()` changes its snapshot, two equivalent builds agree, and a `#[cfg(test)]` function is absent from the ordinary library. The fixture initially failed before the script existed and passed after implementation. The regenerated snapshots contain 21,808 sorted lines for gui, 7,353 for primitives and 12,308 for shadcn.

All three crate roots enable `warn(missing_docs)`. The locked, default-feature documentation build with `-D rustdoc::broken_intra_doc_links` emitted zero diagnostics across the three crates. The shadcn doctest suite passed plain and cold. Each run had **85 passed, 0 failed and 3 ignored**. The 85 comprise 69 headless examples and 16 compile-fail examples. The three ignored snippets predate this round.

## Visibility

The seeded generator for devtools now lives in `gui::random`. Tests re-export the same implementation. The manifests enable the `testing` feature through dev-dependencies. The lockfile contains 465 packages before and after the change. The `gui::testing` module and its cold-frame entry now require a unit-test build or the `testing` feature. The normal library exposes the sanctioned seeded RNG through `gui::random`.

`cargo build --locked -p gui` completed with zero warnings after gating both live-frame measurement helpers. The locked shadcn build and dependency bans also passed.

## Folded issues

The additive CodeBlock implementation, caller migration and final removal each passed `cargo check --locked -p shadcn --all-targets`. The vega verdict scored 99/100 across the 25 code-block demos, including Markdown. Streaming, Markdown and start-line numbering each scored 100. An initial verdict caught a misaligned gutter when line numbers crossed from 999 to 1000. Reserving space for the widest line number restored the baseline.

- 226. The previous signatures rejected both getter closures with E0308. `MenuEntry::checked` and `QuestionnaireRoot::item_value` now forward `IntoValue` to the primitive bind. Seeded tests read later caller writes and verify that a user change invokes the callback while the caller retains ownership of the displayed value.
- 236. Direct-child `show`, `each` and `dynamic_view` formerly expanded despite a fallthrough restyle. The common expansion path now reports the control name before creating a row. The generated test reproduced the missing fault and passed after the fix.
- 237 (D164). The original stream unmounted once and evaluated 26 bindings on a one-character append. CodeBlock now accepts a source value, a fixed language and a per-line marking callback. Retained rows keep their text, outgoing grammar state and token signal. A changed line propagates highlighting only until its outgoing state converges. All existing callers now use the source API. The release harness measured zero setups and unmounts, one retokenized line and one shaped line in each case. Bindings were 1 for an append, 3 for adding a line and 1 for a middle edit. It also checks the surviving row identities.
- 238 (D163). Closed by decision. D163 identifies the eager-row issue as ledger 239 and brief 238. The release keeps the eager item and place signals and row scope. Burst 30 measured 2,146 allocations against the 2,150 ceiling in three plain and three cold runs (`docs/m10/toast-alloc-r1-report.md:686-691`). Ten mounted rows account for 30 allocations. A binding can retain the Copy handle and first read it after setup. The workload meets its budget.
- 241. Fixed by deliberately refreshing nine `typed_parts` stderr fixtures and the `overlay_parts` fixture for `popover_panel_without_root`. Trybuild compares the complete normalized diagnostic, including rustc's example implementors. The source cases still make the same bad calls and assert the primary error. Both suites passed plain and cold.
- 242. Removed `Presence::render` and `Present::render` after confirming they had no production callers. `Present::view` tracks the current state, keeps the same node when hidden and unmounts it when gone. The presence tests passed plain and cold.

## Public items removed or gated

### shadcn and primitives

The shadcn entries cover both the crate-root re-exports and the paths under `shadcn::code_block`.

| Item | Disposition and reason |
| --- | --- |
| `code_block(props, content, lines)` | D164 replaced the iterator-of-lines signature with `code_block(props, content, code: impl IntoValue<String, M>)`. Supplying the source lets the block retain rows across edits. |
| `CodeBlockLine` | Removed the caller-owned line record, its `tokens` and `variant` fields, and its `new`, `tokens` and `text` methods. The block now owns each line's current source and tokens. Callers mark lines through `CodeBlock::mark`. |
| `code_block_lines` | Removed the helper that allocated plain line records. Plain code uses the same source entry point as highlighted code. |
| `highlighted_lines` | Removed the factory for pre-highlighted line records. `CodeBlock::language` selects the grammar for the mounted block. |
| `highlight_code` | Removed the public whole-source tokenization function. A mounted block must keep grammar state across edits to limit re-highlighting to affected lines. |
| `HighlightedToken` | Made the token record, including its `content` and `colors` fields, internal to CodeBlock. The block creates and updates its own paragraph spans. |
| `TokenColors` | Made the `light` and `dark` token palette internal. The mounted paragraph selects the appropriate color when the theme changes. |
| `primitives::presence::Presence::render` | Removed. It chose open, hidden or empty from a single value and could leave a mounted description stale. |
| `primitives::presence::Present::render` | Removed. It attached stage reporting to the same one-time decision. `Present::view` binds mounting, visibility and inertness to subsequent changes. |
| `primitives::select::Select::parts_held` | Gated for tests. Its weak reference lets a lifetime test detect when the select's private parts are released. |

### gui

Gated entries are available in unit tests or with the crate's `testing` feature. The debug-only hooks also require debug assertions.

| Item | Disposition and reason |
| --- | --- |
| `gui::testing` | Gated the module and its public contents. The inventory below lists the supported test workloads. Production devtools use `gui::random::Rng`. |
| `ScrollHandle::live` | Gated the live-handle count used to detect leaks after a scroll scope is disposed. |
| `window::Offscreen::field_writer_name` | Gated the thread-name probe used to verify whether an offscreen fixture started a field recorder. |
| `field::measure_steady_frames` | Gated the harness that counts UI-thread allocations while the field recorder runs. |
| `field::Watch` | Gated the public re-export, including the `window` and `backstop` fields. Replay tests override watchdog limits to exercise timeout paths. |
| `field::replay_with_watch` | Gated the replay entry point that accepts test limits and an engine-start fault. Production replay derives its watchdog from the log. |
| `engine::GateFault` | Gated the public debug re-export, including `Gate` and `ReleaseAtThaw`. The variants select deliberately broken admission and thaw behavior for referee tests. |
| `engine::inject` | Gated the debug switch that installs or clears a simulated gate fault on the current thread. |
| `engine::held_asks` | Gated the debug counter used to measure how often queued work queries a frozen, pending or disposed owner. |
| `engine::stored_kinds` | Gated the list of user-code storage sites observed on the current thread. Tests use it to verify coverage of those sites. |
| `layout::engine::set_memo_min` | Gated the threshold override used to force small columns through layout memoization in tests. |
| `layout::engine::check_passes` | Gated the per-node layout-budget diagnostic used by the pass-count tests, including its `typed::check_passes` path. |
| `layout::engine::check_passes_split` | Gated the diagnostic that separates strict typed-subtree failures from bridge-region measurements, including its `typed::check_passes_split` path. |
| `text::Glyphs::test_glyph` | Made crate-private. It selects a fixed glyph from the shipped font for renderer self-tests. |

The `gui::testing` gate covers these public names and associated items.

| Names under `gui::testing` | Reason for the gate |
| --- | --- |
| `in_check`, `check` | Debug fixtures execute a closure in a cold fork and inspect the result or rejection. |
| `seeds`, `run_seeded` | Generate and replay the seed sequence for a failing test. |
| `both_passes`, `Pass` (`Measured`, `Cold`, `scenario`, `measured`) | Run scenario measurement and cold comparison under the appropriate instrumentation. |
| `Rng` (`new`, `next_u64`, `below`, `index`, `unit`, `chance`, `pick`) | The test import now re-exports the generator from `gui::random`. Production devtools and tests share its deterministic implementation. |
| `Scheduler` (`new`, `seed`, `rng`, `now`, `set_limit`, `spawn`, `spawn_after`, `random_delay`, `tick`, `run_until_parked`, `advance_clock`, `advance_to_next`, `run_to_end`, `is_idle`, `log`) | Takes over the clock and controls task ordering so concurrent scenarios can be reproduced from a seed. |
| `Topology` (`Wide`, `Deep`, `Mixed`, `Narrow`, `ALL`, `of_seed`), `MAX_DEPTH` | Define the shapes and recursion bound for generated layout fixtures. |
| `RandomTree` (`new`, `len`, `is_empty`, `mutate`, `toggle_parent_override`, `mounted`, `element`) | Generates editable trees and independently rebuilds their expected output. |

The supporting helpers `app::measure_live_frames`, `window::measure_live_frames` and `engine::in_cold_frame` were already crate-private. Their build gates now match their test callers.

## Failure classes and evidence

| Class | Test and observable failure |
| --- | --- |
| 7, nesting | `a_bare_control_rejects_restyle_before_running_its_rows` puts each control kind directly under a box. The original path silently ran the child. |
| 8 and 13, identity and work per edit | `code_stream_keeps_a_partially_written_line_mounted` compares live frame node IDs and per-interaction counters. The original append remounted its row. |
| 11, independent comparison | `edited_lines_match_a_fresh_whole_source_tokenization` compares retained output after each edit with tokens from a fresh whole-source pass. |
| 18, stale setup reads | The two `getter_wrapper_tracks_*` tests mutate the external value after construction and exercise the callback independently. The old wrappers rejected the getter at compilation. |
| 26, one public path, and test-only exports | `test_public_addition_and_test_only_function` changes the fixture's public surface and requires a mismatch. It separately checks ordinary, hidden, test-only and feature-gated functions. |
| 27, stale presence at setup | Removing the two snapshotting render methods leaves `Present::view` as the rendering path. The presence tests exercise open, kept and gone states and disposal during notification. |
| 28, ratchet strength | The fixture compares snapshot bytes. The streaming harness requires exactly one retokenized line for the three specified edits and compares work across successive appends. |

## Verification

- After the visibility and signature changes, `python3 tools/public_api.py --write` regenerated `docs/api/gui.txt`, `docs/api/primitives.txt` and `docs/api/shadcn.txt`. A fresh `python3 tools/public_api.py` matched all three byte for byte. Both the workspace comparison and the deliberate public-addition fixture passed in `tools/test_public_api.py`.
- The focused getter, bare-control, highlighter, truncation, presence and typed/overlay tests passed in normal and cold runs. The ignored release CODE harness also passed in both modes.
- The locked workspace build passed. The Apple linker warned that the docs example exceeded its compact-unwind table size. The default gui library build emitted zero warnings.
- All three touched crates passed Clippy with `-D warnings`. Dependency bans and `python3 tools/score.py` passed. The scoreboard shows a historical full-gallery verdict of 85/100. The focused code-block verdict was 99/100 with zero demos below baseline.
- The round 1 engineering run of `tools/check.sh` passed the locked workspace build, formatting, all-target Clippy for gui, primitives and shadcn, dependency bans and scoreboard ratchets. The local log is `docs/m10/api-check-complete.output`. The orchestrator owns the pre-commit run.

## Round 2

| Review finding | Reproduction and change |
| --- | --- |
| A downstream struct literal could break without a snapshot diff. | The fixture added a private field to `Position { pub x: i32 }`. The old snapshot stayed identical. A downstream rustc invocation accepts `Position { x: 0 }` before the change and rejects it afterwards. The renderer now records struct constructibility, stripped fields, enum exhaustiveness, variant forms and field visibility. The fixture also covers tuple fields and `#[non_exhaustive]` on a struct, enum and individual variant. |
| Test counters remained callable. | Snapshot assertions initially found `Keyed::work`, `Registry::visits`, `Menu::sub_visits` and `Carousel::prune_work`. Test builds retain their counters and the primitives `testing` feature forwards to `gui/testing`. The default builds omit the registry, keyed-map and pruning counter writes. |
| Sibling CodeBlocks each loaded the grammars and themes. | After warming up, mounting four Rust blocks instead of one allocated 378,782 times and 117,329,864 bytes more. Each consumer provided assets in its private setup scope. A process-wide `OnceLock` now initializes the assets once. Each block retains its own highlighting session and line state. The same three additional blocks measured 1,460 allocations and 635,723 bytes, plain and cold. The harness asserts both budgets. |
| The freeze check was never invoked. | With a temporary `pub fn api_round_two_stale_probe()`, the wired `tools/check.sh` printed the unexpected public signature. The probe was then removed. The offline gate compares the snapshots, runs the fixtures and checks typed-part diagnostics. `score.py --release` also compares the snapshots and returns a failure on drift. The pre-regeneration release scoreboard printed `FAIL  R8 public API snapshots` and exited 1. The other R8 checks belong to RELEASE. |

An external renderer probe found another snapshot error. Rustdoc lists the definition of `PixelRect` under private `scene_types`, while apps import `gui::scene::PixelRect`. The first re-export fixture exposed unnameable structs and missed the public alias. The renderer now follows public module and re-export edges, including renamed modules and glob imports. It uses the defining path when that path is public. The fixture also covers an inferred type reachable only through a function signature.

The counter sweep found seven more test-only size probes in primitives. `Carousel::kept_slides`, `Menu::kept_rows`, `Slider::kept_thumbs`, `Splitter::kept_panel_nodes`, `Stepper::kept_steps`, `Tabs::kept_tabs` and `Tree::kept_focus` measure the amount of state retained by their respective component. Their only callers are size or leak assertions, so each requires `testing`. Removed the uncalled `gui::style::TextDecorations::held`. Layout visit counts, worker work totals, frame inspection, reactive probes, accessibility probes, list cardinalities and compositor residency all have production callers.

The `CODE-MEASURE` release runs also rechecked append, line addition and middle edit. Each interaction retokenized and shaped one line with zero setups and unmounts. Binding counts were 1, 3 and 1. The per-block tokenization probe uses a labelled signal only with the explicit `shadcn/testing` feature. This lets the integration harness observe actual tokenizer work. The ordinary release binary compiles out both the signal and its write.

The Markdown replay parses its fixed script once and advances a UTF-8 byte cursor as chunks arrive. Blocks keep their ordinal keys. A fence mounts after its language header is complete and its copy action follows the closing delimiter. Each block owns its visible byte count. A new chunk updates the previous tail and newly visible blocks in one batch. The fence regression initially showed a blank paragraph after the first source chunk. The plain and cold scenario now retains the frame node and displays the six revealed bytes, `export`.

The seeded generator now uses the same SplitMix64 mixing and unbiased bounded sampling as replay. Production devtools access it within gui. External tests import it through `gui::testing::Rng`. The docs specify which anchor-ancestor scroll requests dismissal, which button border a token paints, and which accessible names each primitive's `set_names` replaces. The additional shadcn sample covered four Bubble constructors or methods, six Attachment methods, five InputGroupControl methods and five MessageScroller accessors or scroll actions.

D165 treats `CodeBlockProps` and `CodeBlockContentProps` as growable configuration. Both retain readable fields and `Default`. The by-value setters are `variant`, `size`, `wrap`, `line_numbers` and `start_line`. The style, size and line-mark enums are non-exhaustive. The seven example files construct these options with the setters. D166 applies the same classification to gui inputs, while gui-produced reports expose readable fields and closed values keep literal construction. The reviewed exceptions live in `tools/api_closed_values.tsv`, one reason per canonical type. An unlisted literal fails comparison and regeneration. The approved layout literals are `Anchor` (two edges), `Offset` (pixel and fractional terms) and `Place` (two alignments). The `layout::Schedule` re-export, `layout::Node` alias and `LayoutTree::with_schedule` constructor are public under test or testing builds. Production `LayoutTree::new` uses the environment-selected schedule and a private initializer. The memory report uses the crate-private node alias. `layout::Stats` retains its existing `Default` because the production `FrameReport` derives and uses it.

Ten typed-part fixtures now compile the same invalid compositions as doctests. All require E0277. The card and navigation cases also require E0308, and the unlabelled group requires E0061. The two trybuild harness functions remain for the other cases and passed plain and cold. Stable rustdoc accepted an unrelated error in an E0277 example, so the gate runs the filtered doctests under the pinned nightly. Replacing the orphan popover call with a call to a nonexistent function produced E0425. Nightly failed that single case with the expected E0277 missing. The original snippet was restored. The local red log is `docs/m10/api-r2-wrong-reason.output`.

The focused code-block verdict scored 99/100 across all 25 demos, with zero failures. The Markdown demo scored 100/100. The plain and cold shadcn doctest runs each passed 69 runnable examples and 26 compile-fail cases. Three examples remain explicitly ignored. The attachment example now builds its content and mounts the resulting element. Strict rustdoc for gui, primitives and shadcn passed with missing docs and broken links denied. The shadcn all-target check and Clippy with denied warnings passed. The first-chunk fence scenario passed plain and cold. The targeted primitive counter suites passed 11 tests per mode, and the holder suites ran four per mode.

D167 keeps the renderer extension API public. Its immutable IDs stay opaque. Apps construct keyframes, so `Keyframe` follows the builder rule. D168 confirms that `Curves`, `Oklch` and `Motion` stay opaque. The closed-value list includes the fixed `Flex` shorthand triple and the integer origin and extents of a `PixelRect`.

**Proposed failure class 29.** A shared resource can be initialized inside its first consumer's private scope, making siblings rebuild it. Warm the resource, mount one consumer and then several siblings, and measure the incremental cost. The owner must outlive the siblings that share the resource. Per-consumer state must still be independent when one sibling changes or unmounts.

### Final snapshots

After LAY-ORACLE handed over the classified layout API, `python3 tools/public_api.py --write` regenerated all three default-feature snapshots. The shape inventory has 21 approved literal types and zero unapproved literals. `ColorRole`, `MessageScrollerDirection` and `RangeEnd` appear as non-exhaustive enums under their public module paths.

| Snapshot | Lines | Structs | Enums | Approved literals |
| --- | ---: | ---: | ---: | ---: |
| `docs/api/gui.txt` | 19,870 | 290 | 98 | 12 |
| `docs/api/primitives.txt` | 8,167 | 165 | 72 | 9 |
| `docs/api/shadcn.txt` | 13,809 | 241 | 95 | 0 |

The final offline `tools/check.sh` exited 0. A fresh rustdoc build matched all three snapshots byte for byte. All seven freeze fixtures and all ten pinned-nightly typed-part diagnostic cases passed. The locked all-target workspace build, changed-file rustfmt check, Clippy for gui, primitives and shadcn with denied warnings, dependency bans and scoreboard ratchets passed. The Apple linker emitted its compact-unwind size warning during the build. The lockfile has 465 packages, the same count as HEAD.

An independent `python3 tools/score.py --release` run exited 0 and printed `PASS  R8 public API snapshots`. The scoreboard counted 3,132 test functions and 41 flows. The remaining R8 obligations stay with RELEASE. The complete local results are in `docs/m10/api-r2-end-to-end.output` and `docs/m10/api-r2-release-pass.output`.

## Round 2 — D165 props (helper)

D165 and D166 preserve readable fields on growing input records. Each crate defines one local `setters!` macro in its `lib.rs`. It emits documented, by-value `#[must_use]` methods, including const setters for copyable values. Existing builders continue to supply their specialized operations. Design defaults come from the corresponding Vega tokens.

### primitives

- Non-exhaustive enum — `Activation`, `Arrows`, `Bars`, `Delimiter`, `DrawerModal`, `FinalFocus`, `HourCycle`, `Lifetime`, `ListFocus`, `NumberStyle`, `OnChange`, `OpenFocus`, `OtpPattern`, `Pace`, `PinKind`, `Policy`, `RangeEnd`, `Sensitivity`, `SignDisplay`, `SwipeWay`, `Unit`, `UnitWidth`, `WeekdayFormat`, `WheelSteps`, `Wrap`.
- Non-exhaustive output — `ArrowPlace`, `Day`, `Indicator`, `Missing`, `MissingRoot`, `RangeDay`, `Reach`, `Resolved`, `Row`, `SwipeMove`, `Thumb`, `Typed`.
- Non-exhaustive with Default — `AccordionOptions`, `AlertDialogOptions`, `CalendarOptions`, `CarouselNames`, `CarouselOptions`, `ComboboxConfig`, `Constraints`, `DateFieldOptions`, `DateStrings`, `DialogOptions`, `DrawerOptions`, `Hotkey`, `HoverCardOptions`, `ListConfig`, `MenuOptions`, `NavOptions`, `NumberConfig`, `NumberFormat`, `NumberNames`, `OtpConfig`, `OtpNames`, `PaginationNames`, `PaginationOptions`, `Panel`, `PinCode`, `PinConfig`, `PinNames`, `PopoverOptions`, `Popper`, `ProgressText`, `RangeOptions`, `Rotation`, `SavedLayout`, `ScrollAreaOptions`, `Separator`, `ShowOptions`, `SliderConfig`, `SliderNames`, `SplitterOptions`, `StepperNames`, `Steps`, `TabsOptions`, `TagsConfig`, `TagsNames`, `TimeFieldOptions`, `ToasterOptions`, `TooltipOptions`, `TooltipOverrides`, `TreeConfig`, `VirtualizerOptions`.
- Non-exhaustive with required constructor — `Checks`, `CommandItem`, `Item`, `Keymap`, `Known`, `SectionItem`, `TreeData`.

### shadcn

- Non-exhaustive enum — `Accent`, `AccordionFrame`, `AlertKind`, `AlertVariant`, `AttachmentMediaVariant`, `AttachmentOrientation`, `AttachmentSize`, `AttachmentState`, `BadgeKind`, `BadgeVariant`, `BaseColor`, `BubbleAlign`, `BubbleReactionsSide`, `BubbleVariant`, `ButtonSize`, `ButtonVariant`, `CalendarLayout`, `Case`, `ChartIndicator`, `ChartMark`, `ColorRole`, `Corner`, `DrawerFrame`, `EmptyMediaVariant`, `FieldKind`, `FieldLegendVariant`, `FieldOrientation`, `FieldTransition`, `Font`, `FontRole`, `Footer`, `Heading`, `HoverOn`, `Ink`, `InputGroupAlign`, `InputGroupButtonSize`, `ItemMediaVariant`, `ItemSize`, `ItemVariant`, `Leading`, `MarkerVariant`, `MenuAccent`, `MenuFrame`, `MenuItemVariant`, `MessageScrollerDefaultScrollPosition`, `MessageScrollerDirection`, `MessageScrollerScrollAlign`, `OtpSlots`, `QuestionnaireShortcuts`, `RadioChecked`, `Radius`, `RadiusStep`, `SelectPadding`, `SelectPosition`, `SelectSize`, `ShadowStep`, `SheetSide`, `SidebarCollapsible`, `SidebarMenuButtonSize`, `SidebarMenuButtonVariant`, `SidebarMenuSubButtonSize`, `SidebarSide`, `SidebarVariant`, `Size`, `TextSize`, `TextStep`, `ToastKind`, `ToggleSize`, `ToggleVariant`, `Tracking`.
- Non-exhaustive output — `Colors`, `MessageScrollerScrollable`, `MessageScrollerVisibility`, `QuestionnaireAnswer`, `QuestionnaireProgressState`, `TextStyle`.
- Non-exhaustive with Default — `AccordionParts`, `AlertDialogProps`, `AlertParts`, `AttachmentProps`, `Backdrop`, `BadgeParts`, `BubbleProps`, `CalendarLook`, `CardParts`, `CarouselProps`, `ChartCrosshair`, `CheckParts`, `ChoiceCardParts`, `CloseParts`, `CodeBlockParts`, `CollapsibleOptions`, `ColorUse`, `CommandParts`, `CommandProps`, `ControlBox`, `Corners`, `Density`, `Design`, `DialogParts`, `DialogProps`, `DrawerParts`, `Elevation`, `EmptyParts`, `Field`, `Focus`, `Fonts`, `InputGroupParts`, `Invalid`, `KbdParts`, `LeadingScale`, `Level`, `Menu`, `MenuDensity`, `MenuItem`, `MenuParts`, `MenuRootProps`, `MenubarParts`, `MessageProps`, `MessageScrollerProps`, `MessageScrollerScrollOptions`, `Motion`, `OtpParts`, `OverlayParts`, `Pad`, `Palette`, `Palettes`, `PanelEvents`, `Parts`, `SelectParts`, `ShadowScale`, `SidebarMenuButtonProps`, `SidebarParts`, `SidebarProps`, `SliderParts`, `Spacing`, `StateTones`, `StepOptions`, `StepperOptions`, `SwitchParts`, `TableDensity`, `TableParts`, `TabsParts`, `TextRole`, `TextRoles`, `Theme`, `ThemeSpec`, `Tone`, `TooltipParts`, `TooltipProviderProps`, `TrackingScale`, `TypeScale`, `TypeStep`.
- Non-exhaustive with required constructor — `ButtonColors`, `BySize`, `ChartPie`, `ChartRow`, `ChartSeries`, `ChartTooltipItem`, `ChartXy`, `DrawerProps`, `QuestionnaireItem`, `QuestionnaireProps`, `Toast`, `ToastAction`.

`Palette` and `Palettes` have neutral colour defaults and generic constructors. `Flat`, `Linked`, and `ToastId` keep their engine data private to the crate. `DesignHandle`, `ThemeHandle`, and `QuestionnaireChoiceProps`, `QuestionnaireInputProps`, `QuestionnaireNavProps` retain their existing opaque builders and caller-location tracking. The two fields formerly named `default` on `Constraints` and `BySize` are `default_size`, preserving the normal Rust default-construction path.

The non-exhaustive unit tokens `AttachmentActions`, `Content`, `CardScope`, `CardHeaderScope`, `EmptyScope`, `EmptyContentScope`, `ItemContentScope`, `ItemGroupScope`, `QuestionnaireActions` are supplied by the scoped component builders.

### Closed values

- `SystemDate` contains the civil year, month and day. `DateEntry` and `Time` consist of their precision and editable calendar or clock segments.
- `DateRangeEntry` and `DateRange` are endpoint pairs. `Boxes` holds the trigger and content bounds that callers pass to `Grace::leave`.
- `selection::Rows` combines the selected rows and range anchor. `SliderValues` contains the ordered thumb values. `Pressed` wraps a boolean.

### Callers

- `crates/primitives/src/` — `splitter.rs`.
- `crates/primitives/tests/` — `blocks.rs`, `dates.rs`, `form_controls.rs`, `form_time_field.rs`, `menus.rs`, `overlays.rs`, `select_lists.rs`, `structure.rs`.
- `crates/shadcn/src/` — `alert_dialog.rs`, `button_group.rs`, `carousel.rs`, `combobox.rs`, `command.rs`, `context_menu.rs`, `design/vega.rs`, `dialog.rs`, `drawer.rs`, `dropdown_menu.rs`, `hover_card.rs`, `input.rs`, `input_otp.rs`, `lib.rs`, `number_field.rs`, `pin_input.rs`, `popover.rs`, `questionnaire.rs`, `resizable.rs`, `scroll_area.rs`, `slider.rs`, `sonner.rs`, `tabs.rs`, `tags_input.rs`, `tooltip.rs`.
- `crates/shadcn/tests/` — `callbacks.rs`, `content_measure.rs`, `flow_content.rs`, `flow_data.rs`, `flow_form.rs`, `flow_menu.rs`, `initially_open.rs`, `theme_reactive.rs`, `theme_values.rs`.
- `crates/shadcn/examples/` — `app/dashboard.rs`, `app/form.rs`, `app/shell.rs`, `docs/docs/mod.rs`, `docs/docs/theming.rs`, `docs/pages/accordion.rs`, `docs/pages/attachment.rs`, `docs/pages/bubble.rs`, `docs/pages/carousel.rs`, `docs/pages/chart.rs`, `docs/pages/chat.rs`, `docs/pages/combobox.rs`, `docs/pages/command.rs`, `docs/pages/demo_chat.rs`, `docs/pages/dialog.rs`, `docs/pages/form_cards.rs`, `docs/pages/form_stepper.rs`, `docs/pages/message.rs`, `docs/pages/message_scroller.rs`, `docs/pages/pagination.rs`, `docs/pages/prompt_input.rs`, `docs/pages/sidebar.rs`, `docs/pages/stepper.rs`, `docs/pages/thread.rs`, `docs/pages/trace/chat.rs`.

### Verification

- `cargo check --locked -p shadcn -p primitives --all-targets --keep-going` passed.
- `cargo test -p shadcn --locked --doc -- --test-threads=2` passed. It ran 95 doctests and ignored three.
- The eight selected primitives integration targets passed 384 tests plain and 384 with `GUI_COLD_CHECK=1`.
- `cargo build -p primitives -p shadcn --all-targets --locked` passed. The linker emitted its large unwind-section warning for the docs example.
- Both responsive-field scenarios in `flow_form` failed on the newly enforced bare-control restyle fault. An error list can resolve to no box, and its boxes already use automatic width. Skipping that redundant restyle passed both scenarios plain and cold.
- The nine selected shadcn integration targets passed 97 tests plain and 97 with `GUI_COLD_CHECK=1`. Both runs ignored four measurement-only tests. The strict public API snapshot check reported zero unapproved literals in either crate.
- `cargo build -p shadcn --examples --locked` passed, including the parked app. The docs example emitted the same linker warning.
- `cargo clippy -p primitives -p shadcn --all-targets --locked -- -D warnings` and the scoped `git diff --check` passed.
- The helper's final `python3 tools/score.py --measure` exited 0 with 60 cases, zero failed commands and zero counter regressions. Two concurrent runs each appended 272 rows stamped 23:00. The ledger records no process ID, so either block could belong to this helper. Compared with the 22:41 baseline, all six gated counters held steady in both blocks.
- In the first 23:00 block, instructions rose by 55,670,000 for `slice/options mount n=10000`, by 1,497,000 for `slice/select open n=1000`, and by 816,000 for `slice/select close n=1000`. In `slice/tab change not kept n=5`, allocations rose by 1 and instructions by 100,400. In `slice/tab change kept n=500`, bytes rose by 480 and instructions by 79,800.
- In the second 23:00 block, only `slice/tab change not kept n=500` rose, by 8 allocations, 410 bytes and 13,000 instructions.

## Round 2 — D166 gui types (helper)

D167: Curves opaque by the general rule (runtime state; architect's (a) example corrected). D168 records the correction. The engine owns the private Own, Run and CurvePlay state. Apps configure MotionStyle and Keyframe. Motion and Oklch retain their existing opaque constructors and accessors.

### Classification

The inventory counts 204 distinct struct definitions before the migration. Re-exports count once. Of those, 187 are outside the layout-engine claim. The following names use source-module paths to distinguish identically named types.

- **App-written (44)**. `app::DebugTools`, `app::RunOptions`, `canvas::Camera`, `canvas::WorldText`, `chunk::DataItem`, `chunk::plot::YAuto`, `edit::Preedit`, `element::Announce`, `element::InputMode`, `element::Relations`, `element::Semantics`, `element::ValueRange`, `events::Modifiers`, `field::App`, `figure::Dash`, `figure::Figure`, `figure::PathStyle`, `figure::Stroke`, `focus::FocusScope`, `gpu::GpuOptions`, `layer::DismissPolicy`, `list::virtual_list::Anchor`, `motion::Keyframe`, `motion::MotionStyle`, `motion::Pose`, `shape::Backdrop`, `shape::Decoration`, `shape::EdgeBar`, `shape::InsetLayer`, `shape::OverlayBorder`, `style::BackgroundImage`, `style::ContentStyle`, `style::Effects`, `style::FontFamily`, `style::LinearGradient`, `style::ResolvedText`, `style::Ring`, `style::ScrollFade`, `style::Shadow`, `style::Style`, `style::TextDecoration`, `style::TextStyle`, `style::Transform`, `text::settings::TextSettings`.
- **Engine-written (56)**. `access::AccessStats`, `access::RowFault`, `chunk::GridData`, `chunk::plot::Hover`, `chunk::readback::Readout`, `chunk::runtime::FrameInfo`, `chunk::runtime::SeriesPages`, `chunk::store::ResidentPage`, `component::InstanceInfo`, `component::Stats`, `component::control::DuplicateKey`, `component::control::StructureStats`, `compositor::thread::FrameStat`, `devtools::Hang`, `events::ClickEvent`, `events::DragEvent`, `events::KeyEvent`, `events::PointerEvent`, `events::TouchEvent`, `events::WheelEvent`, `field::replay::Unresolved`, `heap::Heap`, `heap::ThreadHeap`, `inspect::Footprint`, `inspect::FrameReport`, `inspect::LayoutDiff`, `inspect::NodeChange`, `inspect::Owner`, `inspect::PaintStats`, `inspect::Raster`, `inspect::Repaint`, `inspect::Spread`, `inspect::Timings`, `interact::ImeTarget`, `layer::PointerOutside`, `layout::Visits`, `list::virtual_list::ListLayout`, `list::virtual_list::RowLayout`, `mailbox::Closed`, `motion::Moment`, `motion::StageReport`, `placement::Placement`, `priority::Applied`, `process::Usage`, `reactive::runtime::LateWrite`, `reactive::trace::Graph`, `reactive::trace::ReactiveTrace`, `reactive::trace::SignalRef`, `reactive::trace::SignalValue`, `scene::Drawn`, `scene::GpuPasses`, `scene::Held`, `scroll::ScrollChild`, `style::Painted`, `window::Wake`, `window::decoration::Chrome`.
- **Testing-feature exports (39)**. `compositor::Hit`, `compositor::MainFrame`, `compositor::MovingNode`, `compositor::Presented`, `compositor::PropertiesDelta`, `compositor::ShownSpan`, `compositor::ThumbNode`, `compositor::WheelInput`, `compositor::input_log::FieldFacts`, `compositor::input_log::Header`, `compositor::input_log::InputLog`, `compositor::input_log::Observed`, `compositor::input_log::Stamped`, `compositor::latch::WheelStep`, `layout::boxstyle::BoxStyle`, `layout::frame::Layer`, `layout::frame::Look`, `layout::leaf::ImageMeasure`, `scene::Changed`, `scene::Chunk`, `scene::Clip`, `scene::ClipNode`, `scene::Display`, `scene::EffectNode`, `scene::GroupTransform`, `scene::LayerStage`, `scene::Properties`, `scene::Scene`, `scene::State`, `scene::TransformNode`, `text::Caret`, `text::InlineSlot`, `text::Paragraph`, `text::PlacedBox`, `text::Run`, `text::Target`, `text::TextMetrics`, `text::access::TextRun`, `text::gamma::GammaParams`.
- **Crate-local (31)**. `access::RowSource`, `canvas::Placed`, `canvas::Shaped`, `canvas::TextBody`, `canvas::WorldSnapshot`, `chunk::kinds::BarParams`, `chunk::kinds::LineDash`, `chunk::kinds::LineParams`, `chunk::kinds::MarkView`, `chunk::kinds::candles::CandleParams`, `chunk::kinds::heatmap::HeatmapParams`, `chunk::kinds::scatter::ScatterParams`, `chunk::series::Column`, `chunk::series::Columns`, `chunk::series::Node`, `chunk::series::PageData`, `element::IconSpec`, `figure::Curve`, `figure::Subpath`, `gesture::Press`, `layout::leaf::Object`, `overlay::Overlay`, `sum_tree::Totals`, `text::fonts::GlyphImage`, `text::settings::ClearTypeTuner`, `text::settings::WindowsRegistry`, `text::settings::XSetting`, `text::settings::XSettings`, `value::marker::Bound`, `value::marker::Fixed`, `value::marker::Source`.
- **Opaque (8)**. `canvas::ObjectId`, `canvas::WorldView`, `chunk::store::PageLayout`, `component::Shared`, `compositor::NodeKey`, `place::Place`, `scene::ChunkId`, `text::fonts::GlyphKey`.

The nine closed values outside the layout-engine group are listed below.

| Type | Reason for exhaustive construction |
| --- | --- |
| `geometry::Bounds` | An origin and two extents define the logical rectangle. |
| `scene::PixelRect` | An integer pixel origin and two physical extents define the scissor rectangle. |
| `color::Color` | The four channels define the colour. |
| `style::Calc` | The three coefficients define the affine length. |
| `style::Corners` | One radius per corner defines the value. |
| `style::Edges` | One value per physical edge defines the insets. |
| `style::Flex` | Grow, shrink and basis are the three components of the flex shorthand. |
| `style::GridSpan` | Start and span define one axis of grid placement. |
| `style::Stop` | Position and colour define the gradient stop. |

The audit also covered types outside the 204 baseline. `Animation` and `FieldConfig` are app-written. `Oklch`, `Motion`, `Curves`, `BufferId`, `KindId`, `DrawId`, `ComputeId`, `TextureId` and the renderer context wrappers are opaque. `scene::Item` is a non-exhaustive enum. A custom chunk kind can read a series’ resident pages and grid samples through its upload context.

### Existing defaults on engine-written reports

The 56 engine-written types gained no setters or `Default` implementations. All 22 implementations were present at HEAD. Sixteen have workspace consumers and six had no callers. After removing the latter, `cargo check --locked --workspace --all-targets` passed. External rustc trait-bound probes received E0277 for each of the six with normal features and with testing enabled. The final locked all-targets workspace build passed in 9m 30s, and GUI all-targets Clippy with `-D warnings` passed in 2m 10s. The linker emitted its existing unwind-table warning. Targeted rustfmt checks and the scoped `git diff --check` passed. The affected-module unit run (`heap:: process:: list::virtual_list:: inspect:: component::`) passed 201 tests and ignored one.

| Outcome | Types | Existing use |
| --- | --- | --- |
| Kept | `AccessStats`, `Chrome`, `Drawn`, `FrameReport`, `Held`, `LayoutDiff`, `PaintStats`, `ReactiveTrace`, `Timings`, `Visits` | Access update, window startup, GPU frame reset, app frame initialization, paint reset and reactive tracing explicitly call their defaults. |
| Kept | `Footprint`, `Graph`, `Raster` | The derived frame report initializes its footprint. The footprint initializes its graph and raster counts. |
| Kept | `GpuPasses`, `StructureStats`, `Wake` | The stress example reads absent GPU queries with `unwrap_or_default`. The windowed-list integration test initializes its per-step counters, and the compositor test builds a wake fixture from the existing default. |
| Removed | `component::Stats`, `process::Usage`, `heap::Heap`, `heap::ThreadHeap`, `inspect::Spread`, `list::ListLayout` | The engine constructs these from component counts, OS readings, allocation snapshots, percentile values and list geometry. No workspace caller needed to default-construct any of the six. |

### Layout-engine declarations

LAY-ORACLE owns implementation of these 17 declarations in its round 3. The table records the API helper’s classification for that work.

| Category | Declarations (17 total) |
| --- | --- |
| Closed geometry | `typed::Anchor` (two edges), `typed::Offset` (px and fraction), `typed::Place` (two alignments) |
| Opaque type markers | `typed::Row`, `typed::Column`, `typed::Stack` are named by cross-crate `Lay` signatures. Their values carry no app data. |
| Engine-written | `Asks`, `Stats` |
| Internal or testing-only | `cache::Answer`, `cache::Reads`, `calc::CalcSum`, `leaf::Measured`, `InlineBox`, `MeasureReads`, `Schedule`, `typed::Item`, `typed::Typed` |

### Verification

Category (d) accounts for 70 types. An external compiler probe with the testing feature could import the 39 testing exports listed above. The remaining 31 are crate-local.

The normal library exports frame measurements, renderer extension types and the app-facing text API. The testing feature also exposes compositor fixtures, input logs, scene nodes and stages, and text and layout fixtures. Canvas drawing records, glyph raster data, scalar-series reductions, built-in chunk parameters, gesture presses, access row sources and overlays are crate-local. The XSettings and Windows registry readers compile for their own platform or their unit tests. The binding marker types are inferred through trait implementations.

The app and stress examples now construct field options through setters. Event tests use testing constructors where they need a synthetic payload. Primitives and shadcn pass focus trapping by value through `FocusScope::new().trapped(bool)`. The docs benchmark stores its own medians. Style width and height keep the existing `Styled` inputs, including scalar logical pixels.

- `cargo build --workspace --all-targets --locked` passed in 22m 59s. The linker reported a large unwind section, and the build identified an unused page helper, subsequently removed.
- `cargo clippy --locked -p gui --all-targets -- -D warnings` passed in 28m 51s. After the M4 fix, GUI Clippy passed in 5m 33s and the locked all-targets workspace build passed in 12m 03s.
- A downstream `rustc --edition=2024 --crate-type=lib --emit=metadata` probe compiled an external picture and custom chunk kind against the default-feature GUI library. All 70 historical internal import paths tested were inaccessible. A separate probe compiled field access through the inferred return of `Painter::scene()` before the 33 internal records had their fields restricted. After the change, the default library rejects `.scene().chunks` with E0616. Application-side struct updates produced E0639 for the 100 app-written or engine-written inventory types, including `ResidentPage`, and for `Animation` and `FieldConfig`.
- The strict documentation run identified private links after the visibility changes. Those links have been updated.
- Strict GUI rustdoc passed with `-D rustdoc::broken_intra_doc_links -D rustdoc::private_intra_doc_links`. A default-feature check of gui, primitives and shadcn passed. At the GUI helper handoff, the shape gate identified the 17 layout declarations as the remaining work. LAY-ORACLE subsequently classified all 17. The corrected gate finds no unclassified literals across the three crates.
- `python3 tools/score.py --measure` completed 60 cases with zero regressions and zero failed commands before the #247 fix. The post-fix run also completed 60 cases with zero regressions and zero failed commands (exit 0, 3129 tests counted, 41 flows listed). All six ratcheted counters stayed at their preceding values. Two concurrent 23:00 measurements produced different instruction, byte and allocation counts on the tab and select slices. Following the default audit, the 23:17 run again completed all 60 cases with zero gate regressions and zero failed commands. Across its 272 readings, every gated count equalled 22:41. Eight ungated readings rose (six instruction totals, one allocation count and one byte count). An earlier run had six failed commands during simultaneous builds and was discarded.

The scenario command selected these Cargo integration-test targets with `--test`. Both the plain and `GUI_COLD_CHECK=1` runs passed. Each ran 179 gui tests (two ignored), 384 primitives tests and 44 shadcn tests, totalling 607 passes per mode.

| Crate | Integration targets |
| --- | --- |
| `gui` | `signatures`, `dispatch_kinds`, `bindings`, `content`, `decoration`, `chrome_decoration`, `layers`, `text_input_mode`, `tab_after`, `r7_fix`, `interaction`, `k4d_gate`, `field_incidents`, `field_log`, `field_replay`, `plot_marks` |
| `primitives` | `blocks`, `dates`, `form_controls`, `form_time_field`, `menus`, `overlays`, `select_lists`, `structure` |
| `shadcn` | `flow_menu`, `flow_form`, `flow_overlay`, `callbacks`, `theme_values` |

Five extra gui caller targets passed 43 tests in total: `compose_alloc`, `focus_chain`, `k4d_presence`, `relocate` and `retained`. The focus, presence and relocation targets also passed their 34 tests cold.

The unit command was `cargo test --locked -q -p gui --lib -- events:: focus:: chunk:: figure:: canvas:: field:: style:: shape:: motion:: inspect:: list:: text_engine::tests:: text_engine::settings:: compositor_state::tests:: scene_types::tests:: placement:: heap:: mailbox::`. The M4 checks also used `cargo test --locked -p gui --lib m4_ -- --test-threads=1` and `cargo test --locked -q -p gui --lib chunk:: -- --test-threads=1`.

### Issue 247 — GPU M4 pixel-column boundaries

The seeded M4 comparison failed at view 1, column 963 on three consecutive runs. The GPU included sample 4198111, while the CPU ended at 4198110. The older fixture passed three times. The current generator places a sample exactly where the two arithmetic paths disagree. At device x = 0.6, texture origin −4, width 1203 and domain span 16000, the texture-space f32 addition changed the fractional pixel coordinate from 0.6000000238418579 to 0.5999999046325684. The exclusive column boundary moved from 12800 to 12801. The fixed regression uses three samples. Running it against the original GPU packing produced a count of two where the independent expectation was one. It also tests cache invalidation when the next representable position rounds to the same texture-space coordinate.

The runtime splits the device x coordinate into its whole column and fractional phase before the texture-origin subtraction. Bar hit testing and the CPU reference use the same split. The line and candle GPU paths pack the original phase, and the retained cache key includes it. This preserves the original device-pixel boundary even when the translated f32 loses precision.

The fixed case passed against the new GPU packing. All three `m4_` tests passed, including the seeded bit-for-bit comparison. The 32 chunk unit tests, all 536 selected gui unit tests and the 14 cold `plot_marks` integration tests passed.

The release chart benchmark ran `target/release/examples/stress --run chart100m --cycles=0 --monkey=0` three times per series on 10 logical CPUs. The table lists each run’s median GPU chunk-compute time.

| Series | 1-minute load | Chunk compute p50, ms | Median of the three, ms |
| --- | --- | --- | --- |
| Original packing | 4.74–5.46 | 0.33, 0.36, 0.50 | 0.36 |
| Fixed packing | 8.30–8.89 | 0.40, 0.49, 0.45 | 0.45 (+25%) |
| Fixed packing at baseline load | 4.56–5.24 | 0.43, 0.49, 0.43 | 0.43 (+19%) |

All nine chart runs passed with 28 drawing frames, 30.5 KB median and 31.6 KB maximum uploads, 10 resident chunks (1.2 GB), and steady UI allocations of 9 / 10 / 11 at p50 / p95 / max. The timing ranges overlap. Equal M4 timing has not been established. Issue #247 records both timing comparisons for the orchestrator.

## Round 3

### Direct output styles (D169, issue 236)

The Field repro and the nested GUI range scenario both failed before the fix. A mounted component or control now keeps its inherited modifier. A direct output placeholder forwards it. A concrete box installs it after its own writes, and a box or a layer ends propagation to descendants. A row created later inherits the same modifier at setup. The row's disposal drops its subscriptions. The public placed-twice check still applies. Positional joins count a range as one child. FieldError now follows the same path as every Field child.

Three issue 236 regressions changed their expected outcome.

| Previous test | Replacement and contract |
|---|---|
| `restyling_a_range_root_reports_its_component_name` | `restyling_a_range_root_keeps_the_component_output` retains the nested component's output. |
| `a_bare_control_rejects_restyle_before_running_its_rows` | `a_bare_control_passes_restyle_to_its_rows` mounts one row for each of show, each and dynamic view. |
| `a_bad_range_restyle_leaves_its_live_sibling_alone` | `a_range_restyle_leaves_its_live_sibling_alone` mounts the conditional row while preserving its sibling. |

`range_restyle_tracks_only_live_box_roots` checks actual heights and frame-node identities through inserts, removal, a tracked height change, hiding and showing. It expects three bindings for three live boxes and zero for a steady or empty range. The seeded structure referee now applies a direct restyle to the generated keyed range on each edit. Wrapper coverage includes responsive and bound Field orientation, ButtonGroup and InputGroup's addon slot. The peer implementations and forwarding rule are in `docs/research-2026-12-01-api.md`.

### Closed-value audit

| Type | Release contract |
|---|---|
| `Time` | Opaque. `new` rejects out-of-range or excess-precision segments. `at` retains its documented empty-segment conversion. |
| `DateEntry` | Opaque. `new` checks clock range and precision. `with_time` filters excluded segments. Provisional typing stays inside DateField. |
| `DateRange` | Opaque. `new` rejects reversed endpoints, `between` and `of` explicitly order them. Either endpoint may still be absent. |
| `SystemDate` | Opaque. `new` round-trips through the chosen calendar, rejecting month or day zero, impossible leap dates and coordinates outside the representable timeline. |
| `DateRangeEntry` | Literal editable endpoint pair. Field validation reads the user's original order. Projection to a calendar selection produces ordered dates. |
| `SliderValues` | Literal form data in thumb index order. Submit serializes the supplied vector. Movement sorts its candidate before applying the spacing rule. |
| `selection::Rows` | Literal selection and independently optional range anchor. The selection itself owns run validity. |
| `hover::Boxes` | Literal trigger and content rectangles used by hover geometry. |
| `toggle::Pressed` | Literal boolean with exactly two possible values. |
| `Color` | Literal SDR sRGB per D170. Painting and conversion replace NaN with zero and clamp every channel, including straight alpha. `Oklch` retains out-of-gamut values. |
| `Bounds`, `PixelRect` | Logical and integer pixel rectangles respectively. Their fields define origin and extents. |
| `Edges`, `Corners` | Independent values at four edges or corners. The receiving style property and concrete box determine used values. |
| `Calc`, `Stop` | Affine length coefficients and a gradient colour/position pair. Positions resolve in the consuming gradient. |
| `Flex`, `GridSpan` | Flex shorthand and grid placement inputs. Grid line zero is automatic and a zero span resolves to one in the layout backend. |
| `typed::Anchor`, `Offset`, `Place` | Pairs of anchor edges, offset coefficients and alignments. Each pair defines the entire value. |

All eight negative downstream probes originally compiled. Each opaque type now has a literal-construction probe for E0451 and a field-assignment probe for E0616. The release fixture checks all four shapes against the pinned snapshots. Constructor tests check leap days, out-of-range clock values, partial entries and reversed endpoints.

### Colour consumers and setters

Two red D170 tests observed a NaN blue channel in the GPU parameter array and a composite of `(2, -3, NaN, 1)` where opaque red was expected. `Color::to_rgba` gives consumers normalized SDR channels. Blending, opacity, colour conversion, glyph rasterization, GPU parameters, chunk words, canvas dust accumulation and colour keys use the shared channel rule. Hex already supplies byte-bounded RGB and opaque alpha. Float conversion clamps alpha and RGB.

`Fonts::heading(Heading)` sets the field and `heading_family()` resolves the sans fallback. The CalendarOptions setters accept an optional weekday and optional strings, with locale fallback at use. `Popper::arrow` accepts dimensions or `None`. The field/method sweep also found QuestionnaireItem's three one-way flag setters. Each now accepts a boolean and the shipped callers pass their intended value.

### Append cost and visual verdict

| Existing rows | Setups | Unmounts | Rerun bindings | Modifier evaluations | Range expansion allocations | Plain frame allocations | Styled frame allocations | Added by restyle |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 16 | 0 | 0 | 0 | 1 | 34 | 103 | 107 | 4 |
| 256 | 0 | 0 | 0 | 1 | 34 | 117 | 123 | 6 |
| 1,024 | 0 | 0 | 0 | 1 | 34 | 125 | 131 | 6 |

The release harness asserts equal range expansion allocation counts across all three sizes. For complete frames it checks a maximum restyle cost of six allocations and a spread of at most two. It also checks zero steady-frame bindings and modifier calls. The plain-frame growth on append is filed under API / POST-RELEASE / minor in `docs/issues.tsv` (row 250). The full `score.py --measure` run recorded 63 cases, zero regressions and zero failed commands.

The Vega Field and ButtonGroup verdict scored **96/100 over 23 demos**. All 23 met their committed per-demo baselines. `FieldResponsiveDemo.vue` scored exactly its baseline of 36.7, below the runner's absolute threshold of 75, so the verdict command exited 1. The comparison with page coverage exited 0.

### Verification

The locked workspace all-targets check passed. Each plain and cold run passed 12 GUI unit tests (including the seeded structure referee and CPU/GPU colour repros), 14 restyle scenarios, 20 primitive unit tests, 36 date/time integrations, 58 shadcn integration tests, the select popup-arrow test, five questionnaire doctests and eight pinned-nightly privacy doctests. The ignored release measurement ran separately.

The pinned snapshot writer regenerated 19,872 gui lines, 8,173 primitives lines and 13,810 shadcn lines. All four invariant-bearing date types are recorded as `opaque private_fields`; Color remains literal. The release comparison printed `PASS R8 public API snapshots`. RELEASE owns the remaining R8 checks and the project-wide release decision.

`tools/check.sh` exited 0 with `check: PASS`. The locked workspace build, changed-file formatting, Clippy with warnings denied for all three crates, dependency bans, scoreboard ratchets, snapshot comparison, seven snapshot fixtures and the pinned error-code doctests all passed. The macOS linker emitted a non-fatal compact-unwind size warning while linking the all-targets build.
