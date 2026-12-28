# T-438: NATIVE-GAPS
> What gui does not offer and no app has needed yet.

- **priority**: low
- **effort**: L

## Criteria
- [ ] What gui does not offer and no app has needed yet.

```gherkin
Scenario: Issue #1252
  Given the closures gui and shadcn keep
  When every_closure_kept_is_stored_or_said_why and every_kept_closure_is_reviewed run
  Then both pass, with a reason for each closure

Scenario: Issue #1220
  Given an iOS app with a file it has written
  When the user exports it and chooses a folder in Files
  Then the file is in that folder and the app is told so

Scenario: Issue #1221
  Given an iOS app under ThemeMode::System, open and active in light mode
  When iOS turns dark on its schedule
  Then the app turns dark without being left first

Scenario: Issue #1223
  Given crates/gui-display/examples/save_panel_check.rs running on an unlocked Mac
  When a person clicks Save in each panel
  Then it prints PASS

Scenario: Issue #1229
  Given two paragraphs selected in a selection area, the second with an exit animation
  When the second is removed and Copy runs while it leaves
  Then what is copied has no text of the second

Scenario: Issue #1230
  Given texts of groups G, H and G in reading order and all of G selected by Select all
  When a text of G grows
  Then only the texts of G are selected

Scenario: Issue #1236
  Given "Xin chào." typed in an input on a Mac
  When the user dictates a sentence after it and corrects a word of that sentence by voice
  Then a space comes before the sentence and the corrected word replaces the old one

Scenario: Issue #1240
  Given two branches of a `dynamic_view` that attach one TextRef to their text, the first with an exit
  When the second comes in and the first still leaves
  Then the TextRef gives the lines of the second, and still does once the first is gone

Scenario: Issue #1241
  Given a text field hidden by its parent's bound display and another shown field with the same TextField
  When the parent is shown again
  Then the debug check names a TextField shown by two fields

Scenario: Issue #1242
  Given a focused 500 px text field with its caret past 50 px
  When a 50 px field of the same TextField takes its place
  Then the caret is in view without typing

Scenario: Issue #1243
  Given a window on a real iPhone or Mac whose last picture was presented and never shown
  When nothing changes after it
  Then the window still comes to show that picture

Scenario: Issue #1258
  Given a dialog on screen whose button the next frame, not presented yet, replaces
  When that button is pressed
  Then the dialog stays open and nothing is clicked

Scenario: Issue #1260
  Given a dialog, a sheet, a drawer or a popover with a text field, on an iPhone
  When it opens
  Then the panel has focus and the keyboard stays down until the field is tapped

Scenario: Issue #1261
  Given a popover with a command in it, on an iPhone
  When it opens
  Then its search field has focus or not as the owner decides, by one rule for every command

Scenario: Issue #1264
  Given a dialog, sheet or drawer with a `.footer`, taller than what a phone's keyboard leaves
  When its last field is tapped
  Then the field and the footer are both in view, and the header and body scroll above the footer

Scenario: Issue #1265
  Given a sheet or a drawer on an iPhone with a home indicator, its keyboard down
  When it is open
  Then its content and its footer clear the status bar and the home indicator

Scenario: Issue #1266
  Given a plain scroll container on an iPhone
  When a finger scrolls it and lets it glide
  Then its scrollbar shows while it moves and fades once it rests, as a virtual list's does

Scenario: Issue #1267
  Given a bottom drawer with a `.footer`, resting at a snap point that shows part of it
  When it is open
  Then its footer is in view, or the drawer says why it is not

Scenario: Issue #1269
  Given a focused field, and a layout that moves it in a later pass of the frame
  When the keyboard rises over it
  Then the field is in view in that frame, and stays away once the reader scrolls it away

Scenario: Issue #1270
  Given a dialog or a sheet with a `.footer` and its corner X, taller than its room
  When its body scrolls
  Then nothing shows under the X, and a panel that fits has the boxes it had

Scenario: Issue #1271
  Given a layout that moves the focused field in the last pass a frame may have
  When the field comes to have the focus
  Then it is in view once the page rests

Scenario: Issue #1272
  Given a box with `width: 200px; max-width: fit-content` in a container 300 px wide
  And content that is 100 px wide on one line
  When it is laid out
  Then the box is 100 px wide, as in Chrome

Scenario: Issue #1273
  Given a multi-line field with `width: 100%` holding "one extraordinarily two" in a fit-content box 64 px wide
  When it is laid out
  Then the box is as wide as "extraordinarily", as in Chrome, and crates/gui/tests/chrome_one_pass/textarea_min_content.bugs is deleted

Scenario: Issue #1259
  Given master
  When `cargo test -p gui --test shown_reads` runs
  Then it passes, each read of laid-out geometry either through `Shown` or listed with why
```

## Notes

- lane: normal
- status: parked
- round: 0
- note: chatcn filed most of these. Each was looked for in crates/ at a96aefa3 and is still missing. Take one when an app needs it.

### Open issues

- #1258 (fixed, systemic) · 2026-12-28 · agent · from cove · owner NATIVE-GAPS: a press on a button inside a dialog closed the dialog as if it were outside, when an update that was not on screen yet had replaced the button. `dismiss_outside` (crates/gui/src/interact.rs) read a target that is gone as outside every layer. | 2026-12-28 agent: D564, the presented frame says what each node was in; crates/gui/tests/layers.rs, `a_press_on_a_node_replaced_since_it_was_shown_is_still_inside_its_layer` and the six tests after it
- #1260 (fixed, systemic) · 2026-12-28 · agent · from cove · owner NATIVE-GAPS: on an iPhone a dialog with a field opens with the keyboard over it, because opening focuses its first Tab stop. | 2026-12-28 agent: D565, crates/shadcn/tests/open_auto_focus.rs
- #1261 (wontfix, minor) · 2026-12-28 · agent · from #1260 · owner NATIVE-GAPS: a dialog or popover that holds a command still opens with the keyboard up on an iPhone, because `command_input` (crates/shadcn/src/command.rs) and the list combobox (crates/shadcn/src/combobox.rs) focus their search field themselves as they mount, and D565 lets such focus win. Needs a decision: a palette is opened to type in. Found by Codex by reading; not run. | 2026-12-28 orchestrator: a search field keeps focusing itself; Cove's picker keeps its field and its results above the keyboard
- #1264 (fixed, systemic) · 2026-12-28 · agent · from cove · owner NATIVE-GAPS: on a phone with the keyboard up, a dialog's footer scrolled away with its content, and a sheet's or a drawer's could leave the window. | 2026-12-28 agent: D567, crates/shadcn/tests/modal_footer.rs
- #1265 (open, minor) · 2026-12-28 · agent · from #1264 · owner NATIVE-GAPS: sheets and drawers do not read the safe area, so with the keyboard down their edge can lie under the status bar or the home indicator. `modal_layer` (crates/shadcn/src/dialog.rs) clears it for centred panels only, and the drawer's `modal_layer_with` never. Found by reading; not seen on a device. Clearing it changes their look.
- #1266 (fixed, systemic) · 2026-12-28 · agent · from cove · owner NATIVE-GAPS: a plain scroll container showed no scrollbar while a finger scrolled it, nor for a wheel the UI is asked of first: only what the compositor scrolled itself counted (`Scrolls::touched`, crates/gui/src/compositor/scroll.rs). | 2026-12-28 agent: D568, the two `a_scrollbar_shows_*` tests of crates/gui/src/compositor/tests.rs
- #1267 (open, minor) · 2026-12-28 · agent · from #1264 · owner NATIVE-GAPS: a drawer resting at a partial snap point has its footer below the screen, because `placed` (crates/shadcn/src/drawer.rs) moves the whole drawer down by `snap_offset`. Older than D567. Found by Codex by reading; not run.
- #1269 (fixed, systemic) · 2026-12-29 · agent · from #1264 · owner NATIVE-GAPS: what has the focus was brought into view in the frame's first pass only, so a layout that settles in a later pass could push it out again (`keep_focus_in_view`, crates/gui/src/interact/in_view.rs). | 2026-12-29 agent: D570, crates/gui/tests/focus_in_view.rs
- #1270 (fixed, minor) · 2026-12-29 · agent · from cove · owner NATIVE-GAPS: with a typed footer the corner X stays put, so rows of a dialog's or a sheet's body scrolled through it. | 2026-12-29 agent: the body starts below the X while it does not fit (`clears_close`, crates/shadcn/src/dialog.rs), crates/shadcn/tests/modal_footer.rs
- #1271 (open, minor) · 2026-12-29 · agent · from #1269 · owner NATIVE-GAPS: a layout that moves the focused field in the fourth and last pass of a frame leaves it out of view, because `settle` (crates/gui/src/app.rs) runs after the first three only and D570 ends the reason with the frame. Found by Codex by reading; not run.
- #1272 (open, minor) · 2026-12-29 · agent · from Cove T-251 · owner NATIVE-GAPS: `max_width(Length::FitContent)` is silently read as no maximum, because `Len::auto_or_length` (crates/gui/src/layout/boxstyle.rs) turns `FitContent` into `auto` for a minimum and a maximum, while CSS gives `max-width: fit-content` a meaning. Found by reading; not run.
- #1273 (open, minor) · 2026-12-29 · agent · from Cove T-251 · owner NATIVE-GAPS: a multi-line field's min-content width is zero, because `width_constraint` (crates/gui/src/layout/leaf.rs) wraps its text at 0, so a box that hugs it can break its words; Chrome keeps the longest word of a `field-sizing: content` textarea, as a paragraph does. Measured: 64 px against Chrome's 95 (crates/gui/tests/chrome_one_pass/textarea_min_content). Fixing it widens rows that hold a textarea in little room.
- #1259 (open, minor) · 2026-12-28 · agent · from #1258 · owner NATIVE-GAPS: `input_reads_geometry_only_through_what_was_shown` (crates/gui/tests/shown_reads.rs) fails on master: `now`, `keeps_latch` and `scrolls_on` of crates/gui/src/interact.rs read the laid-out scroll and are not in its `ALLOWED` list. Each needs a look at whether it may, then a line there or a read through `Shown`.
- #1252 (open, minor) · 2026-12-28 · agent · from #1244 · owner NATIVE-GAPS: two lists of kept closures are out of date, so their tests fail on master: `every_closure_kept_is_stored_or_said_why` (crates/gui/tests/kept_closures.rs) misses `CHECKS` and `Answer` of crates/gui/src/speech.rs, and `every_kept_closure_is_reviewed` (crates/gui/tests/process_state.rs) misses `Answer` and `MessageScrollerViewport.before` of crates/shadcn/src/message_scroller.rs. Each needs a look at how the closure is called, then its line.
- #1243 (open, long-term) · 2026-12-27 · agent · from STALE-PICTURE · owner NATIVE-GAPS: a present that is lost on a real device would stay on screen, because `present_to` (crates/gui/src/gpu/mod.rs) clears `stale` as it submits, and the frames after it have no damage and present nothing. Seen only in the iOS Simulator (10 of 102 quick drags; avoided there by D552), never looked for on a device. macOS is told of a drawable that was never shown (gui-display/src/presented.rs) and uses it for telemetry only; iOS is not wired. Numbers: docs/research-2026-12-27-lost-present.md. | 2026-12-28 agent: field data cannot show it: all 208,690 presents of 12 iPhone sessions carry a shown time, taken from the next drawable or a prediction, never from the display.
- #1240 (open, minor) · 2026-12-27 · agent · from TEXTFIELD-EXIT · owner NATIVE-GAPS: a leaving copy keeps its TextRef (layout/place.rs:184, component/presence.rs leaving_copy clears node_ref but not text_ref), so a branch that comes in with the same TextRef may be refused as a duplicate and the reference may give the outgoing layout, or nothing once the copy is gone. Found by Codex by reading; not run.
- #1241 (open, minor) · 2026-12-27 · agent · from TEXTFIELD-EXIT · owner NATIVE-GAPS: a hidden text field that gave its claim to a shown one (layout/field.rs claim_fields) may not ask for it again when it is shown while the other is still mounted, as an unchanged input can skip the patch: two mounted fields then share a TextField with no panic. Found by Codex by reading; not run.
- #1242 (open, minor) · 2026-12-27 · agent · from TEXTFIELD-EXIT · owner NATIVE-GAPS: a narrower field that takes over a focused TextField opens at the old scroll offset, so a caret past its width is out of view until the next edit: the reveal was already taken by the field before it. Run on 2026-12-27: 500 px to 50 px stays at offset 0, with and without an exit.
- #278 (open, long-term) · 2026-12-02 · orchestrator · from CHATCN-F · owner NATIVE-GAPS: Reduced motion in gui makes every transition instant; chatcn's rule (references/chatcn-docs/motion.md) keeps short opacity fades and drops only movement and scale. A 'fades only' reduced-motion policy would let chatcn follow it (crates/chatcn/src/motion.rs reduced()). | 2026-12-26 triage: re-homed POST-RELEASE->NATIVE-GAPS; read in the code at a96aefa3, still there
- #298 (open, minor) · 2026-12-03 · orchestrator · from CHATCN-B04 · owner NATIVE-GAPS: gui image() always covers its box; there is no contain fit, so chatcn ImageFit::Contain (lightbox, tall images) sizes the box from the aspect instead of the image node fitting itself. | 2026-12-26 triage: re-homed POST-RELEASE->NATIVE-GAPS; read in the code at a96aefa3, still there
- #301 (open, minor) · 2026-12-03 · orchestrator · from CHATCN-B04 · owner NATIVE-GAPS: gui text has no break-anywhere (overflow-wrap:anywhere) wrapping: a long unbroken token in chatcn inline code or markdown overflows its line instead of wrapping. | 2026-12-26 triage: re-homed POST-RELEASE->NATIVE-GAPS; kept open, needs a run or a closer read to confirm
- #317 (open, long-term) · 2026-12-03 · orchestrator · from CHATCN-B07 · owner NATIVE-GAPS: chatcn workflow zooms only with its controls: gui::events::WheelEvent carries no modifiers and there is no pinch event, so Ctrl+scroll and pinch zoom are not possible; scroll pans | 2026-12-26 triage: re-homed POST-RELEASE->NATIVE-GAPS; read in the code at a96aefa3, still there. WheelEvent::modifiers exists (events.rs:133); what is left is pinch
- #345 (open, long-term) · 2026-12-03 · orchestrator · from CHATCN-B01 · owner NATIVE-GAPS: No per-part fault boundary: a caller's data renderer that panics in chatcn message_parts takes the whole message down instead of one part | 2026-12-26 triage: re-homed POST-RELEASE->NATIVE-GAPS; read in the code at a96aefa3, still there
- #353 (open, minor) · 2026-12-03 · orchestrator · from CHATCN-B03 · owner NATIVE-GAPS: gui has no screen capture (getDisplayMedia equivalent) and ImageSource exposes no pixels to crop: chatcn composer region-capture takes the frame as a typed ImageSource plus an optional gui::Pixels copy to crop from; the capture flight to a flyTo target is not drawn (no cross-tree position query). Add a screen-frame source and ImageSource::pixels()/crop. | 2026-12-26 triage: re-homed POST-RELEASE->NATIVE-GAPS; read in the code at a96aefa3, still there
- #354 (open, long-term) · 2026-12-03 · orchestrator · from CHATCN-B03 · owner NATIVE-GAPS: gui has no audio capture or speech recognition: chatcn composer dictation_button (and voice-first-composer) take status, a 0-1 level and the transcript as typed input from the app; a gui microphone level/speech source would let useChatcnDictation's hook be built in | 2026-12-26 triage: re-homed POST-RELEASE->NATIVE-GAPS; read in the code at a96aefa3, still there | 2026-12-27 agent: ADR-0061 accepted (D547); step 1 built: gui::speech, its rules, log lines, replay and tests (crates/gui/tests/speech.rs), in 27bdb8a0; step 2 built: Apple's recognizer and microphone in gui-display (recognizer.rs, listener.rs), in 585dfd81; Idle and Ended wait for the microphone to be let go (D549); open until the owner's trial with real speech on a Mac and an iPhone
- #369 (open, long-term) · 2026-12-03 · orchestrator · from CHATCN-B02 · owner NATIVE-GAPS: gui has no audio playback or speech synthesis: chatcn read-aloud, voice-message and read-along take a typed player handle (conversation::MessageAudio, driven by the app's backend, or a clock for a known duration) and a synthesizer job; nothing is audible until gui (or an app) supplies an audio backend. | 2026-12-26 triage: re-homed POST-RELEASE->NATIVE-GAPS; read in the code at a96aefa3, still there
- #375 (open, minor) · 2026-12-03 · orchestrator · from CHATCN-B02 · owner NATIVE-GAPS: gui has no file save dialog or print: chatcn export-menu hands downloads to on_download(name, content, mime) and print HTML to on_print; without handlers those actions only report through on_export. | 2026-12-26 triage: re-homed POST-RELEASE->NATIVE-GAPS; read in the code at a96aefa3, still there. gui::pick::save asks where to save on macOS (D536; iOS is #1220); what is left is print
- #1220 (open, minor) · 2026-12-26 · agent · from APP-BASICS · owner NATIVE-GAPS: gui::pick::save answers "not supported" on iOS, whose chooser exports a file that is already written (UIDocumentPickerViewController forExporting) and gives no path to write to: it needs a call that takes the file
- #1221 (open, minor) · 2026-12-26 · agent · from APP-BASICS · owner NATIVE-GAPS: on iOS gui::environment::dark_mode is read as the app starts and each time it becomes active (Control Center and Settings make it inactive), so a change while it stays active, as the automatic one at sunset, shows only once the app is left and opened again (seen in the Simulator). winit tells no theme change on iOS; UIKit's is registerForTraitChanges, iOS 17. It also takes the first scene it finds, so an iPad app with two scenes can read the wrong one
- #1223 (open, minor) · 2026-12-26 · agent · from APP-BASICS · owner NATIVE-GAPS: gui::pick::save: nobody has seen an accept give its path on the real panel. crates/gui-display/examples/save_panel_check.rs passes the name, the refused second chooser and the cancel; the accept needs a person to click Save. In the one run with a person asked to click (2026-12-26, 0c78500c) no answer came in 2 minutes, and it is not known whether Save was clicked or whether the panel showed in front. By reading, an accept goes through the same handler as the cancel and the open panel.
- #1229 (open, minor) · 2026-12-26 · agent · from cove T-184 · owner NATIVE-GAPS: a selected text that leaves with an exit animation is still copied until the animation ends, then the selection clears. keep_area (crates/gui/src/interact/area.rs) keeps a part whose text is in the frame, and an exiting node is, though inert. Seen with a run (two paragraphs of an `each` with exit_animation: "first\n\nsecond" while the second leaves, nothing after); older than selection_cells.
- #1230 (open, minor) · 2026-12-26 · agent · from cove T-184 · owner NATIVE-GAPS: keep_area (crates/gui/src/interact/area.rs) fills a selection again with every text between its ends, whatever group they are of, so all of a group whose texts have another group's between them takes that in once a text grows, a node comes or a cell spans more. Read in the code by the Codex review, not run; no app interleaves groups.
- #1236 (open, long-term) · 2026-12-26 · agent · from T-438 · owner NATIVE-GAPS: macOS dictation knows nothing of the input's text (crates/gui-display/src/system_text.rs): it cannot read what stands before the caret, so the space and the capital between phrases may be wrong; a correction to a phrase already typed (insertText: with a replacement range) is added, not put in its place; and a line break said before any word is dropped, as winit's view takes no text that begins with one. Read in the code and in winit #4784, not seen with real speech. The way out is the copy of the text iOS has (ADR-0060).
- #418 (open, long-term) · 2026-12-03 · orchestrator · from CHATCN-B08 · owner NATIVE-GAPS: gui has no OS notifications and no window-hidden state, so chatcn's run-notification hook (desktop notification when a run needs input while the tab is hidden) is not built; agent-notification covers the in-app toasts only (crates/chatcn/src/runs/agent_notification.rs) | 2026-12-26 triage: re-homed POST-RELEASE->NATIVE-GAPS; read in the code at a96aefa3, still there. environment::window_visible exists (environment.rs:53); what is left is OS notifications
- #423 (open, long-term) · 2026-12-03 · orchestrator · from CHATCN-B08 · owner NATIVE-GAPS: gui has no embedded web content (iframe/webview), so computer-view's live view is any gui view through ComputerView::live_view, not a live page (crates/chatcn/src/runs/computer_view.rs) | 2026-12-26 triage: re-homed POST-RELEASE->NATIVE-GAPS; read in the code at a96aefa3, still there
- #508 (open, minor) · 2026-12-04 · orchestrator · from CHATCN-B13 · owner NATIVE-GAPS: gui has no locale number formatting: product-card and order-summary write EUR as €165.00, not the locale's 165,00 € | 2026-12-26 triage: re-homed POST-RELEASE->NATIVE-GAPS; read in the code at a96aefa3, still there. primitives::number_format writes numbers, percentages and currency codes in a locale; what is left is the currency symbol
- #563 (open, minor) · 2026-12-05 · orchestrator · from CHATCN-B19 · owner NATIVE-GAPS: gui each has no move (FLIP) transition for keyed rows of varying height, so chatcn knowledge::hybrid_search_box reorders results instantly instead of sliding rows to their new rank over 220 ms on pointer changes (score bars do resize over 150 ms). retrieval_debugger glides because its rows have a fixed height. | 2026-12-26 triage: re-homed POST-RELEASE->NATIVE-GAPS; read in the code at a96aefa3, still there
- #565 (open, minor) · 2026-12-05 · orchestrator · from CHATCN-B19 · owner NATIVE-GAPS: gui Cursor has no Help variant (CSS cursor: help); chatcn knowledge::unsupported_claim uses Pointer. | 2026-12-26 triage: re-homed POST-RELEASE->NATIVE-GAPS; read in the code at a96aefa3, still there
- #596 (open, minor) · 2026-12-06 · orchestrator · from CHATCN-B20 · owner NATIVE-GAPS: gui's windowed list has no horizontal axis, so action-filmstrip (computer_use/action_filmstrip.rs strip) windows by hand: every frame box is built, and only frames within one viewport either side of the strip's scroll view build their screen (read from the strip's ScrollHandle layout). A horizontal list window in gui would let the strip build only the frames in view. | 2026-12-26 triage: re-homed POST-RELEASE->NATIVE-GAPS; read in the code at a96aefa3, still there
- #598 (open, minor) · 2026-12-06 · orchestrator · from CHATCN-B18 · owner NATIVE-GAPS: chatcn leaderboard task tabs: arrow keys are not mirrored right to left; gui exposes no layout direction a component can read | 2026-12-26 triage: re-homed POST-RELEASE->NATIVE-GAPS; read in the code at a96aefa3, still there
- #280 (open, minor) · 2026-12-02 · orchestrator · from CHATCN-F · owner NATIVE-GAPS: gui::Icon (Lucide) lacks ban, hand and wrench; chatcn ships them as SvgIcon statics (crates/chatcn/src/icons.rs, assets/icons/lucide). Add them to gui's embedded set and delete chatcn's copies. | 2026-12-26 triage: re-homed POST-RELEASE->NATIVE-GAPS; read in the code at a96aefa3, still there
- #294 (open, long-term) · 2026-12-03 · orchestrator · from CHATCN-B04 · owner NATIVE-GAPS: chatcn math: TeX is drawn by a small typed parser (fractions, roots, scripts, large operators, accents, delimiters) laid out with flex boxes; no TeX box/glue layout (matrices, align, cases, stretchy delimiters, baseline-exact scripts). Needs a math layout engine in gui (OpenType MATH table) to match KaTeX. | 2026-12-26 triage: re-homed POST-RELEASE->NATIVE-GAPS; read in the code at a96aefa3, still there
- #307 (open, minor) · 2026-12-03 · orchestrator · from CHATCN-B04 · owner NATIVE-GAPS: chatcn markdown: inline math in a paragraph is drawn as Unicode text in a span, not a laid-out formula (spans cannot host elements); display math uses the math element. | 2026-12-26 triage: re-homed POST-RELEASE->NATIVE-GAPS; read in the code at a96aefa3, still there
- #337 (open, minor) · 2026-12-03 · orchestrator · from CHATCN-B03 · owner NATIVE-GAPS: gui does not tell touch from mouse (no pointer: coarse / last pointer kind as a reactive value): chatcn prompt-input submitOn auto should send on Cmd/Ctrl+Enter on touch and keep Enter for a new line, and its text should be 16 px on touch; it treats every device as mouse (crates/chatcn/src/composer/prompt_input.rs key()). | 2026-12-26 triage: re-homed POST-RELEASE->NATIVE-GAPS; read in the code at a96aefa3, still there. environment::touch_primary is a compile-time constant (environment.rs:24); the last pointer kind as a reactive value is still missing
- #348 (open, minor) · 2026-12-03 · orchestrator · from CHATCN-B01 · owner NATIVE-GAPS: chatcn long-message-collapse cannot keep the toggle in place on screen when folding (the doc moves the nearest scroll area): no API scrolls the nearest scroll container by a delta from inside a component | 2026-12-26 triage: re-homed POST-RELEASE->NATIVE-GAPS; read in the code at a96aefa3, still there
- #349 (open, minor) · 2026-12-03 · orchestrator · from CHATCN-B01 · owner NATIVE-GAPS: chatcn sources-first-answer wraps its cards into a grid at narrow widths where chatcn scrolls the row sideways on phones; revisit with a horizontal snap row once gui has scroll snapping | 2026-12-26 triage: re-homed POST-RELEASE->NATIVE-GAPS; read in the code at a96aefa3, still there
- #355 (open, minor) · 2026-12-03 · orchestrator · from CHATCN-B03 · owner NATIVE-GAPS: gui has no IANA time-zone database: chatcn composer schedule_send takes the zone as a name plus a fixed UTC offset in minutes (no DST rules); a gui tz source would let it follow a zone across DST changes | 2026-12-26 triage: re-homed POST-RELEASE->NATIVE-GAPS; read in the code at a96aefa3, still there. primitives::date only turns an instant into a date in a zone (date/mod.rs:58); no local time across a DST change
- #409 (open, minor) · 2026-12-03 · orchestrator · from CHATCN-B02 · owner NATIVE-GAPS: read-along: a text span's background cannot animate its geometry (no clip-path/rect of a text range), so the word highlight moves instantly instead of gliding 150 ms between neighbouring words on a line | 2026-12-26 triage: re-homed POST-RELEASE->NATIVE-GAPS; read in the code at a96aefa3, still there
- #410 (open, minor) · 2026-12-03 · orchestrator · from CHATCN-B02 · owner NATIVE-GAPS: voice-message: no grid-rows (0fr->1fr) height animation, so the transcript opens with a 4 px rise and fade over 200 ms instead of growing its row; the play/pause swap has no 2 px blur (no blur filter, as filed for translate-toggle) | 2026-12-26 triage: re-homed POST-RELEASE->NATIVE-GAPS; read in the code at a96aefa3, still there. the blur is in gui; the 0fr to 1fr row animation is not
- #417 (open, minor) · 2026-12-03 · orchestrator · from CHATCN-B06 · owner NATIVE-GAPS: gui DragEvent x/y on a node that is itself translated (translate_x/translate_y bound to the drag) come back offset by that translation (a card dragged 1019 px reports End at pointer+1019), not in window pixels as documented; chatcn agent-kanban drags an untransformed outer node and moves an inner face instead (crates/chatcn/src/agents/agent_kanban.rs card/face). Also gui has no z-index: a dragged card paints under columns to its right. | 2026-12-26 triage: re-homed POST-RELEASE->NATIVE-GAPS; read in the code at a96aefa3, still there. the coordinates are fixed (events.rs:173); what is left is that gui has no z-index
- #425 (open, minor) · 2026-12-03 · orchestrator · from CHATCN-B08 · owner NATIVE-GAPS: gui has no container-relative units (cqw), so computer-view thumbnails draw a view screen at 768 px and scale it down instead of re-laying it at the thumbnail's size (crates/chatcn/src/runs/computer_view.rs) | 2026-12-26 triage: re-homed POST-RELEASE->NATIVE-GAPS; read in the code at a96aefa3, still there
- #430 (open, long-term) · 2026-12-03 · orchestrator · from CHATCN-B06 · owner NATIVE-GAPS: no IANA time zone database in gui::clock or primitives date: chatcn agent-schedule (crates/chatcn/src/agents/agent_schedule.rs) computes next runs in fixed-offset zones (composer::ScheduleZone), so runs across a DST change are an hour off | 2026-12-26 triage: re-homed POST-RELEASE->NATIVE-GAPS; read in the code at a96aefa3, still there. primitives::date only turns an instant into a date in a zone (date/mod.rs:58); no local time across a DST change
- #460 (open, minor) · 2026-12-04 · orchestrator · from CHATCN-B11 · owner NATIVE-GAPS: A text with inline children cannot bind span styles (text_spans takes no children): canvas redraws a block's review text when the active edit changes (its fill is in a span), and the edit's anchor takes focus back after the redraw. | 2026-12-26 triage: re-homed POST-RELEASE->NATIVE-GAPS; read in the code at a96aefa3, still there
- #489 (open, long-term) · 2026-12-04 · orchestrator · from CHATCN-B13 · owner NATIVE-GAPS: gui has no map tiles or tile layer: map-placeholder can only take typed input (a static picture and pins), no live map | 2026-12-26 triage: re-homed POST-RELEASE->NATIVE-GAPS; read in the code at a96aefa3, still there
- #509 (open, minor) · 2026-12-04 · orchestrator · from CHATCN-B14 · owner NATIVE-GAPS: system_prompt_editor: after the caller adopts the draft B during a save, a second caller write of the same text (value.replace(B)) is invisible to gui::watch (equal values are filtered, effect.rs:98), so the in-flight answer still shows Saved. The content shown as saved equals the current value, so no data is lost. A fix needs either an unfiltered change source (gui contract) or a caller-side revision on the value. Repro: Codex r3 equal_text_caller_revision_after_adoption_rejects_old_save. Closed at cap 3 (D208). | 2026-12-26 triage: re-homed CHATCN->NATIVE-GAPS; read in the code at a96aefa3, still there
- #571 (open, minor) · 2026-12-05 · orchestrator · from CHATCN-B20 · owner NATIVE-GAPS: gui transitions move in straight lines with a bezier ease; agent-cursor's doc asks for a quadratic-arc glide and a critically damped spring for the label. Built as an inset transition (EASE_IN_OUT) and a 1.15x longer label transition (crates/chatcn/src/computer_use/agent_cursor.rs). | 2026-12-26 triage: re-homed POST-RELEASE->NATIVE-GAPS; read in the code at a96aefa3, still there
- #572 (open, minor) · 2026-12-05 · orchestrator · from CHATCN-B20 · owner NATIVE-GAPS: gui has no forced-colors environment; agent-cursor's 'pointer and label take system colors in forced colors' is not built. | 2026-12-26 triage: re-homed POST-RELEASE->NATIVE-GAPS; read in the code at a96aefa3, still there
- #573 (open, minor) · 2026-12-05 · orchestrator · from CHATCN-B20 · owner NATIVE-GAPS: parallel-tabs 'opening grows the panel from the tile rect' needs a shared-element (rect to rect) transition gui lacks; built as motion::enter scale+fade (crates/chatcn/src/computer_use/parallel_tabs.rs expanded). | 2026-12-26 triage: re-homed POST-RELEASE->NATIVE-GAPS; read in the code at a96aefa3, still there
- #604 (open, long-term) · 2026-12-06 · orchestrator · from CHATCN-B21 · owner NATIVE-GAPS: element-picker takes the preview's element tree as data (PickNode boxes) beside the Screen that draws it: gui has no way for app code to walk or describe the laid-out nodes of a subtree (tag, name, box, padding), so a picker cannot read what the preview actually drew. An inspection API over a subtree (as the devtools Sight reads) would remove the duplicated description. | 2026-12-26 triage: re-homed POST-RELEASE->NATIVE-GAPS; read in the code at a96aefa3, still there
- #663 (open, minor) · 2026-12-07 · orchestrator · from CHATCN-B23 · owner NATIVE-GAPS: gui Span has no name (Span::named) so a test or agent cannot address one run of a rich text; report-dialog names the whole excerpt text node and its test reads the selection through the excerpt's text (crates/chatcn/src/safety/report_dialog.rs) | 2026-12-26 triage: re-homed POST-RELEASE->NATIVE-GAPS; read in the code at a96aefa3, still there
- #685 (open, minor) · 2026-12-08 · owner · from CHATCN-B24 · owner NATIVE-GAPS: gui gaps met by Commerce (B24): no pointer-kind (touch) signal; no sticky table column; no blur filter; no repeating hatch background; no text-field rewrite that keeps the caret (card number regrouping). chatcn helpers Answer, windowed and stars are duplicated across categories (commerce/safety/product_card) and should move to one shared module. | 2026-12-26 triage: re-homed POST-RELEASE->NATIVE-GAPS; read in the code at a96aefa3, still there. touch, blur, sticky and TextField::replace are in gui; the hatch background and a pinned column in the virtual table are not
- #687 (open, minor) · 2026-12-08 · owner · from CHATCN-B27 · owner NATIVE-GAPS: Shell (B27) gaps: no native camera capture; no keyboard inset; no audio host for the voice sheet. | 2026-12-26 triage: re-homed POST-RELEASE->NATIVE-GAPS; read in the code at a96aefa3, still there. environment::keyboard_inset exists; camera and audio do not
- #688 (open, minor) · 2026-12-08 · owner · from CHATCN-B32 · owner NATIVE-GAPS: Voice (B32) gaps: no audio host integration; no native orb drawing; no CSV export for the call log. | 2026-12-26 triage: re-homed POST-RELEASE->NATIVE-GAPS; read in the code at a96aefa3, still there
