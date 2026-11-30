# PORT-content round 1

The content family has zero legacy call sites, down from 33. Issues 29, 116, 175 and 217 are fixed. The changes are in the shared checkout. The attachment comparison remains below its pinned floor.

## User-visible changes

- **Streaming and scrolling (29).** The provider owns a run-once windowed list. A row receives its live index and a computed item for same-key replacements. Demo messages own individual text signals. The timer appends UTF-8 characters to the active message and the renderer binds its paragraphs by index. The real Send-button scenario checks the second token, while the separate paragraph scenario crosses a blank line and a multibyte character. Both assert zero setups, zero unmounts and one binding.
- **Responsive charts (116).** The card supplies the chart's width and default 16:9 aspect ratio. An explicit caller height still works. Grouped bar width, offset and series colours use PLOT-MARKS bindings (214 and 216, fixed at `c2449457`). The test resizes a mounted plot from 180 to 300 px, appends a third category and changes the first series colour. It checks plot identity, painted bar pixels and the hovered group. The parked dashboard uses the responsive chart.
- **Gallery previews (175).** The page owner lifts its current demo descriptions. The Preview/Code wrapper consumes its own description and retains the tab state. The former path that re-invoked the page render from each preview is gone. The gallery test checks that only the page owner calls its render closure, then adds a third demo, changes the playground and loads a verdict badge. The Code tab cuts its source once when its demo mounts.
- **Composition.** Message avatar, body, header and footer use parent-owned builders. A bubble requires its body and owns its reactions. Attachment padding follows the supplied media/content, and its action row owns its buttons. A code block requires its body and owns its header, footer and action rows. A trace disclosure requires both a trigger and content. Questionnaire choices, inputs, errors, action rows and card slots retain the scope of their originating item or form. Typed card composition replaces `CardSection::fill_part`. BASE-MEASURE retains its original parent and count assertions.
- **Layout.** The chart frame and its legend, message groups, trace icons and disclosures, and the questionnaire dialog action row use typed layout. A chart and legend that share one aspect ratio use a fill slot for the plot and a hug slot for the legend. The attachment row wraps, the questionnaire actions share grid tracks and the scroller viewport hosts the virtual list and its positioned controls. Those keep their CSS layout.
- **Live styling.** The tinted bubble uses the theme's OKLCH primary. Scroller animation defaults live in Design. Code-block colours, metrics and copy feedback use live bindings. Trace replay now checks for the intermediate Thinking title and a partial paragraph.

The additional demo sources used under the expanded claim are `pages/demo_chat.rs`, `pages/thread.rs`, `pages/prompt_input.rs` and `docs/prose.rs`. The thread page, prompt input page and shared prose renderer were clean before editing. Other migrated trace callers are chat, reasoning, tool, subagent, stack_trace, plan, terminal, test_results and pages/trace. No GUI source or verdict baseline was edited by PORT-content.

## Measurements and evidence

| Measured change | Setups | Unmounts | Bindings |
| --- | ---: | ---: | ---: |
| Stream one token into the visible reply | 0 | 0 | 1 |
| Append an x-y chart point with axes and a new label | 0 | 0 | 1 |

The plain and cold harnesses each printed these lines.

```text
CONTENT-MEASURE point: setups 0 unmounts 0 bindings 1
CONTENT-MEASURE stream: setups 0 unmounts 0 bindings 1
```

Both tests assert the counts and pass plain and cold. The previous axis implementation ran 20 bindings for the same append. Horizontal grid rules now inherit their ink and share a layout extent. Keyed tick labels keep their nodes, and their row spaces them in proportion to their x values. The append test checks the old tick identities, all three label positions and pixels on the moved grid rules. A separate resize scenario checks uneven x values at widths of 300, 20 and 200 px.

The BASE-MEASURE scheme switch measured 0 setups, 0 unmounts and 9 bindings. The real docs scroller's Send button also exercises the single-token budget. The reader flow scrolls away during a reply, checks that an earlier message keeps its position, and returns to the tail. Additional tests cover same-key replacement without remounting and commands delivered to disposed scroller and questionnaire handles.

## Acceptance gates and review

The targeted Vega run judged all 92 demos on eight pages and scored 98/100, with zero FAIL grades. QuestionnaireShortcutsDemo now scores 100.0, up from 0.0. The select and its chevron sit at the top right of the form. ChartBarDemoLegend also scores 100.0. The comparison command exited 1 on a single row, AttachmentDemo at 99.9 against 100.0. All seven previously compared runs, including the pre-port full Vega run, have identical Rust and Chrome image hashes and record 99.9. D109 classifies this photo-edge difference as sub-visible. The pinned floor is still 100.0, and issue 219 tracks the discrepancy with S9E.

`tools/check.sh` passed the locked all-targets workspace build, changed-file rustfmt, touched-crate clippy, dependency bans and scoreboard ratchets. The only edit to the parked, untracked `crates/shadcn/examples/app/form.rs` was the authorized rustfmt pass. Issue 217 is closed.

GUI test inventories still declare the removed QuestionnaireView.0 field in `crates/gui/tests/process_state.rs` and `crates/gui/tests/kept_closures.rs`. Issue 218 is with K8. The focused inventory test identifies the obsolete field.

The scoreboard counted 3,018 tests, passed all 41 flows plain and cold, and measured 57 cases with zero regressions and zero failed commands.

The reviewer verified that all four round-one findings are closed. The review originally reproduced a same-key row that stayed stale, disposed public handles that panicked, a stale reasoning replay, and an escapable questionnaire navigation control. The revised implementations add live row values, inert late commands, a bound reasoning trace, and parent-owned navigation construction. Four questionnaire compile-fail cases cover constructing an input at form scope, moving an input or complete navigation row to an unrelated container, and passing one form’s navigation to another. The card parent assertions and all three content flow scenarios pass plain and cold. The prompt-input regression also checks that adding and removing a file retains the draft editor’s node ID and text. All 19 touched docs page scripts ran successfully in both modes.

## Round 2

**Resting chart pointer.** Two regression tests compare the mounted tooltip with a freshly mounted chart hovered at the same pixel. On a resize from 180 to 420 px at (130, 50), the bar chart kept Group 1 while the fresh hit selected Group 0. On appending a third point to a 420 px line chart at (160, 50), the tooltip kept Group 0 while the fresh hit selected Group 1. Both reproduced plain and cold.

Issue 220 is with PLOT-HOVER. The shared hit test lives in the private `PlotPicture::hit`. `Plot::build` queries the mounted drawing on pointer movement and clears hover on leave. The engine's resting-pointer convergence reports changes of node under the pointer. Both repros keep the same plot node. The public plot API currently provides neither a query against its updated drawing nor a new hit notification for that change. Both `resting_pointer_tracks_chart_resize` and `resting_pointer_tracks_chart_append` carry `#[ignore = "issue 220: PLOT-HOVER re-hits a mounted plot under a resting pointer"]`. PLOT-HOVER will re-enable them as its regression tests.

**Code-block padding.** The header and footer now supply their body-padding defaults at build time, before the caller's `content_style` closures run in order. The scenario reproduced a 40 px top and 32 px bottom both resolving to 8 px. It checks both builder orders, a live bottom-padding change from 32 to 36 px, and the unconfigured 8 px defaults.

**Style audit.** The audit covered the eight content modules, their mount paths and the shared card sections.

| Builder | Result |
| --- | --- |
| Code block | The footer had the same overwrite as the header. The floating action row also rewrote the fill and ring of each supplied button. Its button and copy-button constructors now supply the floating defaults before caller configuration. The test checks a live fill and a fixed ring on the mounted copy button. Header actions attach the supplied children. The copy button installs clipboard and disabled behaviour at mount. |
| Attachment | The pressable-card helper replaced a caller's background and captured only the fixed ring. The trigger now starts the card builder, so its interaction defaults precede caller styles. The regression changes both fill and ring on the mounted card. Media, content and action builders style their own containers before inserting children. |
| Questionnaire and card | Item visibility used to force flex on the active question, overriding a caller's display binding. Inactive or disabled items still hide. An active item retains the caller's resolved display. The test hides and reveals a question and navigates away and back. Card sections, headers, footers and actions receive their defaults before the caller fills them. Reset attaches a click handler. Navigation and invalid-input styling depend on form state. |
| Message and bubble | Message, avatar, content, header and footer pass a styled container into the caller's builder. Bubble reactions and reaction buttons style the enclosing pill and attach the caller's control as a child. |
| Message scroller | The viewport configuration receives the positioned, sized and masked viewport. The row gap is padding on the scroller-owned wrapper around the caller's row. |
| Trace and chart | Trace disclosure content receives its styled body before mount. The disclosure owns the separate animated wrapper and trigger. Chart container and plot layout apply to owned nodes. Callers configure the returned root. |

**Verification.** The padding, floating-action, attachment-trigger and questionnaire tests each failed against the previous implementation and passed with the fixes, plain and cold. All nine BASE-MEASURE tests and the other nine content tests passed in both modes, including the chart append and token stream at 0 setups, 0 unmounts and 1 binding each. The four touched docs page scripts also passed in both modes. The family scan reported zero legacy sites. `tools/check.sh` passed, and `score.py --measure --flows` exited 0 with 3,024 tests counted, 41 flows passing in each mode and 57 measured cases with zero regressions or failed commands.

Vega judged all 50 demos across attachment, chart, code block and questionnaire, scoring 99/100 with zero FAIL grades. Every chart, code-block and questionnaire demo met its pinned floor. The command exited 1 for the previously recorded AttachmentDemo comparison at 99.9 against 100.0 (issue 219).
