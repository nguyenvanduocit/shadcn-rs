# PORT-base round 1

**Family score is 23 → 0.** The starting revision was `17ec2cdf`. The 23 sites were in the blocks fixture (14), shadcn avatar (5), aspect ratio (1), design and theme providers (1 each), and the library exports (1). The new time-field test target belongs to form. POPFIX landed in `703ee926`. The run-once select now uses the shared `primitives::popper::over` constructor to align its mounted option and trigger by NodeRef. The PRESENCE-EXIT change in the shared tree restored animated-close events.

### Component evidence

The last completed neutral/light Vega run judged 83 demos. Every demo met its committed per-demo floor, including the existing low-scoring item and alert demos. The renderer returned status 1 at 88/100 because 13 demos scored below its absolute 75-point threshold. The per-demo floor comparison returned 0 with no missing demos.

| Component | Port and verification | Vega demos meeting floor |
|---|---|---:|
| Button | Theme/design bindings for variant, size, text, focused border and ring. The icon padding tests check measured geometry. A bound Outline → Default switch retains the focused node. | 12/12 |
| Button group | Horizontal and vertical Lay slots, input fill, parent-owned separator and text cells. | 11/11 |
| Badge | Scheme, corner, density and text bindings. A real badge under an override follows both switches. | 4/4 |
| Card | Scoped header, title, description, action, content and footer. Header grid places the action beside the text. | 1/1 |
| Alert | The root owns variant and icon. Scoped title and description share its grid. Density, text and colors follow providers. | 2/2 |
| Avatar | The root owns image and fallback. Matching stack slots and a keyed decoded image preserve identity through an image load. | 1/1 |
| Label | Hug slot for label text. Disabled interaction and the primitive's NodeRef relation remain available. | 1/1 |
| Separator | The primitive exposes orientation semantics. The styled rule binds its color. | 1/1 |
| Skeleton | The placeholder's pulse and radius stay on its node. The tint follows the theme. | 1/1 |
| Spinner | The icon owns its spin animation. The gallery composes it with button, badge, empty, item and input-group controls. | 10/10 |
| Kbd | Inline keys and groups. Size, padding, radius, type and tooltip colors resolve through design and theme. | 5/5 |
| Empty | Parent-scoped header, media, title, description and actions. Explicit content and header widths govern wrapping. | 6/6 |
| Item | Scoped media, content, actions, header, footer and group separator. The wrapping row supports full-width header/footer and flexible content. | 10/10 |
| Marker | Row and column Lay slots. The root creates the icon and content, with two fill rules for a separator. | 8/8 |
| Shimmer | Theme-bound gradient. The replay signal keys a control node for a fresh sweep. | 8/8 |
| Aspect ratio | The CSS ratio box owns its percentage width and height. The inset content contributes no intrinsic height. The 320 × 180 case and accessibility snapshot passed plain and cold. ADR-0027 excludes ratios on typed containers. | 1/1 |
| Progress | A matching stack slot holds the indicator. The bound value controls both translation and the accessibility range. | 1/1 |
| Design, theme, lib | Providers install the override before constructing the child. Eager elements fail to type-check. The library exports the new scoped APIs. | Covered by the base demos |

### Primitive contracts and C1–C10

- **C1 and C6.** Scenario runs in normal and cold modes cover a mounted page changing scheme, an avatar acquiring a decoded image, nested providers changing a real badge and progress bar, and a focused button changing variant. The five theme-reactive tests cover group invalidation, subtree overrides and zero renders on scheme switches.
- **C2.** Base demos use typed rows and columns for linear arrangements. CSS remains where inline flow, wrapping rows, grid placement, percentage or ratio sizing, and caller-supplied content require it. The base port adds no engine layout fallback.
- **C3.** Rustc rejects the original four misplaced constructors. Card, alert, empty, item and avatar compile-fail doctests cover wrong scopes. Marker and button group own their compound parts.
- **C4 and C5.** Collection and roving use Members order. The collection builds each bound item once, including values without PartialEq. The keyboard table, direction, selection, availability and virtual navigation are exercised by the blocks fixture. The select delegates its live controls relation to `Linked::trigger`. Context, filter, hover, label, separator and visually-hidden retain their existing handle, behavior or leaf contracts. The blocks accessibility snapshot matches. The scoreboard maps the moved fixture to form. The time-field fixture and three tests moved intact to `crates/primitives/tests/form_time_field.rs`, with the same snapshot payloads. PORT-form owns its model migration.
- **C6 and C7.** All 16 blocks scenarios pass plain and cold. They cover animated exit and revival, the unchanged screen-reader snapshot, live accessibility relations to kept content, and the open popup moving to a second handle with the same node ID. The three moved form tests, five base scenarios and five theme-reactive scenarios also pass in both modes. Typeahead owns its reset timer through the instance scope. The disposal-during-search and disposal-during-stage-notification regressions pass.
- **C8.** `base_measure` is registered after the overflow harness. The release scheme switch recorded 0 renders, 0 setups, 0 unmounts and 9 bindings. The final full measure run, including RELOCATE, exited 0 with 31 cases, 0 regressions and 0 failed commands. It counted 2,837 workspace tests against 2,773 in the previous GATE row. The open engine-debt warning was 19 → 23.
- **C9.** The final Vega run includes the typed empty header and themed gallery swatches. All 83 demos met the committed floors.
- **C10 and E.** Component bindings take design and theme handles in setup, including the focused border and ring. Timers use the GUI clock. The guard issues for one Item construction, the Card line-height conversion and the bound button variant are resolved. The three component lint checks passed, and strict targeted Clippy passed for the base fixtures and the docs, stress and app examples. The workspace build and dependency bans passed. `tools/check.sh` exited 1 on formatting in GUI layout and the two presence review fixtures, an unfulfilled lint expectation in the Codex presence fixture, and five pre-existing calendar test unwraps (PORT-data issue 169, introduced in `355d34bd`).

Codex reproduced three IMPORTANT findings and independently verified their fixes. It reran typeahead disposal, the nested override plain and cold, and the four unrelated-parent compile failures. The requested completion row is recorded in `docs/m10/score.tsv`. The changes are uncommitted.

### Coordinated callers

Issue 168 authorized removing the two obsolete avatar exceptions from `crates/gui/tests/component_lints.rs`. The three component lint checks passed after that edit, and issue 168 is resolved.

The scoped card, alert, empty and item change reaches these files. Edits in shared and parked files are limited to affected calls and imports.

- `crates/shadcn/examples/docs/docs/intro.rs` and `crates/shadcn/examples/docs/docs/fidelity.rs`
- `crates/shadcn/examples/stress/scenes.rs`
- `crates/shadcn/examples/app/dashboard.rs` and `crates/shadcn/examples/app/form.rs`
- Under `crates/shadcn/examples/docs/pages/`: `alert.rs`, `card.rs`, `carousel.rs`, `chart.rs`, `chat.rs`, `empty.rs`, `form_cards.rs`, `form_vee.rs`, `item.rs`, `message_scroller.rs`, `questionnaire.rs`, `skeleton.rs`, `spinner.rs`, `tabs.rs` and `tool.rs`.

The separately authorized `stress/scenes.rs::grid_button` call now binds its variant and label to the cell’s count in one mounted button (issue 161). A 2,500-button grid inspection clicked #17, reset, and clicked it again in normal and cold modes, with zero renders on each step. RELOCATE’s requested release harness follows the base line in `tools/measures.txt`.

After POPFIX released its files, PORT-base claimed `crates/primitives/src/select.rs` for its shared popper positioning and bound accessibility relation calls.

Marker and button-group part callers are in the base demo pages and `crates/shadcn/examples/docs/pages/chat.rs`, `crates/shadcn/examples/docs/pages/message.rs`, `crates/shadcn/examples/docs/pages/message_scroller.rs` and `crates/shadcn/examples/docs/pages/input_group.rs`.

## Round 2

The reviewer's sibling example and a swap between two cards both compiled before the fix. A filled card section now carries its originating scope in K6's invariant `ScopedPart`. Only the matching `section` consumes it. The questionnaire demo fills its existing item root through `fill_part`. A runtime scenario checks the actual parent of each header and content node for both a plain container and a questionnaire item.

The audit found one more escape. Empty handed its styled link span to a decorator that could retain it and return a replacement. The caller now supplies the label or clickable span, and Empty applies the link styling inside its description. The trybuild fixture compiled before this change and now fails. Alert and Item keep their styled nodes private and accept child builders whose return type carries the same scope.

Both former avatar orphan cases now have individual trybuild fixtures exercising their original calls. All 15 fixtures passed plain and cold, including the sibling escape and the cross-card swap. Three existing snapshots changed only in rustc's list of example `IntoElement` implementors after the avatar port.

The docs example compiled. `python3 tools/score.py` exited 0 with base at 0 and no ratchet. The run used the orchestrator's corrected 2,838-test floor. The final workspace check passed build, dependency bans and scoreboard. It reported formatting in the concurrently edited GUI layout file `crates/gui/src/layout/patch.rs` and five calendar fixture Clippy errors (issue 169). Formatting of round-2 files and targeted Clippy passed. The second RELOCATE command, filtering `flip_preserves_sibling_writes`, was appended to `tools/measures.txt`.

The 75 runtime orphan checks and eight base scenarios passed plain and cold, including card section mounting, empty-link click handling and compound input width. The release-only base measure was skipped in these scenario runs. The registered RELOCATE command passed on retry and measured two writes on lift and two on dock at each tested size.

**Issue 170 resolved.** The port's hug slot let the compound input occupy the full 332 px before its labels, producing 457 px and a Vega score of 0. A horizontal fill slot restored 332 × 36 and 100/100 with 0.0% difference. All 22 input-group and button-group demos met their floors.
