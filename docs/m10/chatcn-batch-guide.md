# chatcn batch guide

A one-page recipe for a `CHATCN-Bnn` batch (port lane, cap 2). The plan and its decisions are binding:
[chatcn-plan.md](chatcn-plan.md) (D180–D183). The three proof elements built in CHATCN-F are the worked
examples: `send-button` (composer), `thinking-indicator` (conversation), `tool-call` (agents, on the stream).

## Sources, per element

Read these four before writing a line, and build from the behaviour they show. Do not copy doc prose into
rustdoc, and do not copy chatcn icon drawings.

| What | Where | Use it for |
|---|---|---|
| The doc page | `references/chatcn-docs/components/<name>.md` | props, parts, variants, states, keyboard table, a11y, motion |
| The rendered previews | `references/chatcn-docs/previews/<preview>.html` and `.png` | exact spacing, radii, colours, structure |
| The token stylesheet | `references/chatcn-docs/css/3zz00kv63jazz.css` | the `--chatcn-*` values behind a class |
| Cross-cutting rules | `references/chatcn-docs/{data-contract,motion,theming,icons}.md` | the contract, motion and token rules |

- A page names its previews as `preview/<name>-<demo>` links (`grep -o 'preview/[a-z0-9-]*' components/<name>.md`).
- The `.html` file is plain HTML: the rendered DOM without scripts, taken after 5 s of play, so an animated demo
  shows a settled frame. Class names resolve through the stylesheet above. Every capture (HTML and PNG) is in the
  dark scheme (`class="dark"` on `<html>`); the stylesheet has both schemes, so read light values from it.
- All 1739 previews are captured. Should one go missing, `docs/m10/chatcn-capture.sh <shard> <shards>` captures
  what is absent from `references/chatcn-docs/preview-urls.txt` (it skips what exists).
- The tokens are already ported: `chatcn::theme` (`use_chatcn().get()` gives `fg`, `fg_muted`, `border`, `inset`,
  `primary`, the gray ramp, status colours, radii), `chatcn::motion` (durations, easings, scales). Map a CSS
  variable to the token of the same name; do not paste hex values into an element.

## Where files go

For element `message-feedback` in category Conversation (the category is the `chatcn-batches.tsv` one, without
its number):

| File | What |
|---|---|
| `crates/chatcn/src/conversation/message_feedback.rs` | the element: `MessageFeedbackProps`, `message_feedback(...)`, its enums |
| `crates/chatcn/src/conversation/mod.rs` | `mod message_feedback;` and one `pub use message_feedback::{...};` naming its public items (no globs) |
| `crates/chatcn/src/gallery/conversation/message_feedback.rs` | its gallery page: `render()` and `script(&mut Scenario)` |
| `crates/chatcn/src/gallery/conversation/mod.rs` | `pub mod message_feedback;` and one `Page::new("message-feedback", ...)` line in `PAGES` |
| `crates/chatcn/tests/it/conversation.rs` | its scenario tests, named `message_feedback_<what it proves>` |

A category's first page also adds its `Category { title, pages }` to `PAGES` in `src/gallery/mod.rs` and a
`pub mod <category>;` there. Callers write `chatcn::conversation::message_feedback(...)`. Several batches touch the
same `mod.rs` and test file: add your lines, never reorder or rewrite others'. Claim only your own element files
plus those shared files with `guard.py claim`.

## The element

- Props: a `#[non_exhaustive]` struct with `Default`, built with `setters!` for plain fields, a hand-written
  setter taking `impl IntoValue<T, M>` for every value that can change while mounted (read it with
  `crate::read(&value)` inside a binding), and `on_*` setters taking `impl Fn(..) + 'static` stored as
  `Callback`. Controlled and uncontrolled state go through `gui::Bind` as shadcn does (`.model`, `.value`,
  `.default_*`, `.on_change`); see `ToolCall::open`/`default_open`.
- A leaf with no state of its own returns a `Div` (`send_button`). An element that keeps state, timers or a
  watch is a run-once instance: `gui::component::once::component(move || ...)` (`thinking_indicator`,
  `tool_call`).
- **The rule for props that change while mounted.** Setup runs once, so no prop that can change while mounted
  is read untracked in setup: no `gui::untrack(..)`, `get_untracked()`, or `if prop {..}` / `.when(prop, ..)` /
  `.when_some(prop, ..)` on its current value. Instead:
  - A prop that changes a value (a colour, a width, a padding, a label) is a binding: `.border(move || ..)`,
    `.padding_x(move || ..)`, `text_bound(move || ..)`. Every style setter takes a closure.
  - A prop that changes structure (a part that is there or not, a different kind of subtree) goes through
    `show(move || <that prop>, ..)` or `dynamic_view(move || <that prop>, ..)` keyed on that prop alone, never on
    the whole props value, so other prop changes do not remount it.
  - Callbacks: read the props source at call time; a Computed over props never holds the live callback, because
    `Callback` always compares equal. A props change that only swaps a handler leaves the `Computed` holding the
    first one, so a handler is read inside the event handler from the props as given (an untracked read of the
    props `Value`/closure), never from the `Computed` and never captured at setup. `tool_call` keeps the props
    `Value` in a small `Source` and calls `source.now(|p| p.on_retry.clone())` when Retry is pressed; Allow and
    Deny do the same.

  The worked example is `tool_call`, whose props are a closure (`tool_call(move || ToolCallProps::from_part(..))`)
  so every field can change. `let data = Computed::new(move || crate::read(&props));` then each prop is derived
  from `data` where it is used:
  - `variant` (Card or Inline) changes values only: `let inline = Computed::new(move || data.with(|p| p.variant)
    == ToolCallVariant::Inline);` and the card's `.border(move || if inline.get() { 0.0 } else { 1.0 })`,
    `.background(move || (!inline.get()).then(|| c.get().card))`, the header's `.height(move || ..)`.
  - Retry is structure: `show(move || data.with(|p| p.on_retry.is_some()), ..)`, and its click reads the
    callback from the props source then (`source.now(..)`, not `data`).
  - `started_at` is a `Computed` read in the status binding.

  The regression tests `tool_call_follows_a_variant_its_props_closure_changes_while_mounted`,
  `tool_call_offers_retry_once_its_props_closure_gives_one` and `tool_call_calls_the_retry_handler_its_props_hold_when_pressed`
  (`tests/it/agents.rs`) show the shape a batch's own test takes: drive the prop or the handler through a signal the
  props closure reads, and assert the frame (or the handler called) follows.
- Setup may read untracked only what is not a prop: the instance's own signals, and the first value of a
  `gui::watch` source to run the watch's action once at mount (`gui::watch` does not call back for the first
  value).
- Use `dynamic_view` only where the subtree really changes kind (a glyph swap); a value that changes is a
  binding, never a remount.
- Name the nodes a test or the gallery script finds: `.named("<element>-<part>")`.
- A control smaller than 44 px that the page says must be easy to hit takes `.hit_slop(..)` (it widens the hit
  area without growing the box).
- Colours, radii and fonts come from `let c = use_chatcn();` read inside bindings (`move || c.get().fg_muted`,
  `c.mono()`), so scheme and preset switches reach them without a rebuild.
- Motion: `crate::motion` (`enter`, `exit`, `fade_in`, `swap_in`, `pressable`, `popup`, `shimmer`, `blink`),
  under 300 ms, exits shorter than entries, nothing a key press triggers animates. Reduced motion is the
  engine's (`gui::environment::reduced_motion()`).
- Time only through `gui::clock` (`clock::after`, owned by the instance; cancel what you replace), randomness
  only through `gui::random`. No `unwrap`/`expect`/indexing/`as` (workspace lints), no `RefCell`/thread-locals.
- Behaviour from shadcn where a component exists (button, switch, input, collapsible, popover, dropdown menu,
  dialog, tooltip, ...); chatcn's own Menu/Popover/Dialog are in `crate::primitives`. Hooks in `crate::hooks`
  (`use_elapsed`, `use_copy`; stick-to-bottom is `shadcn::message_scroller_provider` with `auto_scroll`).
- Chat data is `crate::contract` (`ChatcnMessage`, `ChatcnPart`, `ToolPart`, `ToolDisplayState`, `Json`).
  Every live demo and test runs on `crate::stream` (`script().user(..).assistant().text(..).tool_call(..)
  .stream_input(..).await_approval(..).output(..).build()`, `ChatcnStream::play`, `resolve`, `stop`).
- Icons: `gui::Icon` (Lucide). A Lucide glyph it lacks goes in `crates/chatcn/assets/icons/lucide/` and one line
  of `glyphs!` in `src/icons.rs`.
- A gap in gui, primitives or shadcn: do not patch them. File it (`python3 .claude/guard/guard.py issue
  CHATCN-Bnn <milestone> minor|long-term|architectural "<text>"`) and build with what exists.

## Lessons from reviews (each failed a batch once)

- State for a session (an edit, a draft, an open note) lives in a scope the session owns: create it in the setup of
  the `show`/`dynamic_view` branch that shows it, so ending the session frees it. Never allocate it in the element's
  own scope per session; that grows until unmount. Test with `s.read(gui::reactive::graph).signals` stable across
  repeated sessions.
- A controlled model can change from outside: whatever your own action does when a state turns on (load drafts,
  focus, start a timer), do it in one watch on the model, not in the action.
- Generated ids never collide with caller ids. An undo or restore checks the current value and doesn't duplicate.
- "Hovered or focused" means focus in any modality, not only keyboard.
- Pointer drag exists (`.on_drag`); a doc that promises dragging gets dragging, not only keys.
- Streaming input: text present at mount has arrived at mount; a parser of untrusted input has a depth limit and
  never drops data after a malformed sequence.
- An `each` row reads its item only through the row's item signal (in bindings, and at call time in handlers),
  never as a setup snapshot: the engine panics with "stale snapshot in each" when the item changes under its key.
- A hidden control (opacity, a11y-hidden) is also not activatable: take it out of the tab order or make it inert.
- Uncontrolled means the component keeps the value (`default_*`); pass a controlled value only when the caller
  gave one. Remember positions by id, never by index into a list that can shift.
- Keyboard: everything the doc's keyboard table lists is reachable by Tab and works by key, tested by key.
- Text edits: an edit whose range is known applies that range; never re-infer it from a text diff (equal labels or
  prefixes put chips in the wrong place). A range kept across time (a review, a pending answer) is rebased when the
  text changes, or rejected when its text no longer matches; it never overwrites unrelated text.
- One eligibility check gates an action for every entry point (key, button, public handle): e.g. no send during IME
  preedit from any of them. A modifier the doc gives another meaning (Alt+Enter = newline) never selects a menu row.
- A dismissal (Escape on a trigger menu) is tied to that trigger instance and cleared when its text goes, not
  remembered by byte offset. Matching rules (file extensions) compare the full value, with no length shortcut.
- A late async answer (a translation, a rewrite) applies only if the state that asked for it is still current.
- Export/import round-trips are lossless for every part kind (one test over all kinds), and text is kept verbatim.
- A value with bounds (a playhead and its duration) is re-clamped when either side changes.
- An action reported to the app (approve, deny, send) is reported once per id until that id leaves the data, and a
  delayed report re-checks that the id still exists. Submit validates every required field, whatever path led there.
- Controlled means the owner decides: a local flag never overrides the controlled value, and model changes flow into
  mounted fields. One timer per behaviour, cancelled on pause or close.
- Caches keyed by id (measured bounds, per-row state) are pruned when the id leaves the data.
- Never pass a callback through a `Computed` or memoized props: `Callback::eq` is always true (issue 288), so the
  copy goes stale. Read handlers from the live props at call time.
- Shared helpers are imported, never copied; if one is private, make it `pub(crate)` in its home module.
- Secrets stay masked on every path out (display, copy, export, cURL), and reveal state is per item, reset when the
  data changes. Ids for derived things (diff hunks) are content-based, so a decision never transfers to other data.
- Stop or cancel moves every pending item to a terminal state; later answers for it are refused by the same check.
  Generated ids never collide with ids that came from outside (transport, caller).
- Values normalise at one entry point, whatever the source (model, typing, history). Scanners of a language track its
  lexical state (strings, text, comments) instead of counting brackets. Diff fallbacks keep multiplicity.
- A handle given to the app (a save, a job) outlives the component: keep its state outside the reactive graph, and
  ignore answers after unmount. A save answer applies only if the baseline is still the one it started from,
  judged by an edit revision counter, not by equal text (A→B→A is a new revision).
- Blur commits only text the user edited; otherwise resync from the model. Every input path (typing, presets, keys,
  sliders) goes through the one clamp. A delay ("show after 300 ms") restarts each time its state is entered.
- A gate is an allow-list (merge only when every required check passed or was skipped), never a deny-list of bad states.
- A deferred edit carries its target's content or a rebased range; it never applies a stale line range. Save keeps each
  line's own ending. Anything read once at setup (a script's length, a list being empty) must still work when data
  arrives after mount. An input clears its draft only when the submit was accepted.
- A controlled status does not lift the component's own in-flight guard: pay/submit/confirm are reported once until
  the status changes. Expiry is judged by the deadline, not by whether its timer still runs.
- Rendered trees key a node by its id when it has one, never by index alone. The latest update for an id wins.
- Parsers: combine UTF-16 surrogate pairs; every input path goes through one entry point with the same limits; a
  wrong shape shows a visible error, never an empty render. Map every validation key the spec allows in one place.
- Submitted sets come from the current options (selected and enabled). Money uses the currency's ISO 4217 minor units.
  ICS: URI-valued properties are not TEXT-escaped.
- Group keys are typed with a total order (numbers by value, then text, nulls last), never JSON text; row ids are the
  group key, not a map position. A capped bin count widens the bin, never piles values into the last bin, and every
  view of the bins (plot, readout, table) uses the same effective width. Keyboard grab follows the doc's keys exactly,
  and Escape restores where the grab started.
- A field or signal made in setup and used inside a `show` branch must survive the branch remounting: nothing in a
  branch's setup writes it (debug panics "a render wrote live state"; release loses the draft). Drafts are one per
  thread or target. State a child sets (hover, a ring) is cleared when the child unmounts. A hold or close timer is
  cancelled on every open, close and user action. Every list in a layout, a transcript included, is the windowed one.
- Since GUI-SHOW-DEDUP (0f909062, D220): `show`, `each` and `dynamic_view` over an equal recomputed value no longer
  stall, and `Callback` equality is `Rc::ptr_eq`. Write the plain form; do not add the old workarounds (a Signal
  written by a watch to force a change, plain closures instead of `Computed`, props re-read through a props
  `Computed` to refresh a callback).
- Safety elements: a host comes from a full authority parse (userinfo, port, IPv6, trailing dot), never a cut at the
  first `:`; a hold-to-confirm never confirms on a tap and auto-repeat never toggles it; a deadline is checked against
  `clock::wall_time()` at the moment of the action, not a ticking signal. Review state (checked, edited) is keyed by
  the value it reviewed, so a new value needs review again. A secret is masked on every path that can show it (the
  "was" line, a source quote). A rejected form can be fixed and sent again. A default "newest" position is resolved to
  a concrete item unless the element is live.
- A gesture is claimed only once it is one (D231): `gui::interact::claim_press()` goes in `DragPhase::Move` after the
  pointer passes `primitives::carousel::CLICK_SLOP`, never in `DragPhase::Start` (Start fires on press, so claiming
  there kills every click). Test both: a drag does not pick, a plain click still does.
- A pointer is hit-tested in the space its targets are drawn in (B21): a scrolled list adds its scroll offset, or
  better, uses the windowed list's own index. An edit mode has an exit on every path (Enter, Escape, Tab, click away,
  unmount): blur commits edited text or resyncs from the model, and only a text change enters the mode. Controls
  hidden at rest (row actions at opacity 0) are not tab stops; reveal them on the row's `focus_within` or reach them
  by key. Every list of rows, including trees and timelines, is the windowed list, and a thumbnail is built only near
  the viewport. A relative time ("5 min ago") reads a clock tick the instance owns, never `now` read once in setup.
- No flattened identity collisions (B18): compare structured values on their structure (a JSON path as key and index
  segments, not `a.b` text) and make imported ids unique (a repeated id gets a fresh one), so two different things
  never compare equal. Press guards come in two kinds, from one shared helper
  (`crate::evals::scores_parts::OnePress`, imported, never copied). A decision (Allow, Ignore, Keep, Undo) uses
  `take`: one answer per state, lifted when that state changes. An action the app answers (Send, Run, Retry,
  Regenerate, Compact, Generate) uses `run`: held only while the app's callback runs, because `Signal::set` drops
  equal writes, so an app that answers with the same state (the same error again) must still hear the next press
  (B18, B22). An unknown number (a missing
  logprob, a limit of 0) is left out or shown as unknown, never counted as the best value. No size cap may silently
  degrade a result (a diff over N cells becoming a whole swap): use a linear-space algorithm, or show the cap.
- A selection is kept by what it means (a bin by its range, a row by its id), never by an index into data that can
  rescale; when nothing means the same any more, the selection goes. Two figures shown together (a date and the days
  left) come from one computation. A missing number is shown as unknown, never as the best value (an outage without
  a percent is not 100% up); a zero or negative limit gets its own state, not a forecast.
- Format and parse pairs round-trip for every form the formatter emits. Searches (next runs, matches) are bounded by
  the data's own structure, not an arbitrary cap that silently returns fewer results. Time zones are typed rules
  (standard offset plus DST rule), never one fixed offset for a zone that changes.

## Shared-tree hygiene

- Never name a type `Ctx` (`tools/score.py` counts `Ctx<` as a legacy call site and the ratchet fails for everyone).
- Other sessions run `tools/check.sh` on the shared tree: keep your files rustfmt- and clippy-clean as you go,
  not only at the end.

## Done means (the per-element standard)

1. Every prop, part and variant in the doc's tables.
2. Every state the page lists has its look (compare with the preview PNG).
3. The keyboard table and roles: focus order, Escape, arrows, live regions, names (`aria_label`), aria-disabled
   (`.unavailable`) where the page says the control stays focusable.
4. Motion with the listed durations.
5. Built from shadcn where it can be, styled with `use_chatcn()`.
6. Clock and random through gui; no unsafe, no panic.
7. A gallery page and scenario tests, passing plain and with `GUI_COLD_CHECK=1`.
8. Where gui lacks a capability (video, audio capture, maps, TeX, Mermaid, camera, web content) the element takes
   the data as a typed input and draws the rest; the gap is filed naming the element.

## A gallery page

`render()` builds its own state (a `ChatcnStream`, signals) and returns `page_frame(title, lead,
[example(caption, preview), ...]).into_element()`; the shell has installed the shadcn theme and chatcn's ink
preset around it. `script(s)` drives it and takes frames: `s.frame("ready")?`, `s.wait(Duration)`,
`crate::gallery::click_named(s, "<node>")?`. `tests/it/gallery.rs` plays every registered page's script, plain and
cold, so a page that panics or stalls fails there.

## A scenario test

```rust
mod support;
use support::*;

#[test]
fn message_feedback_thumbs_down_asks_why() {
    let mut s = mount(|| chatcn::conversation::message_feedback(Default::default()));
    click(&mut s, "message-feedback-down");
    assert!(has(&s, "message-feedback-reason"));
    assert_eq!(with_role(&mut s, "Button").len(), 2);
}
```

`tests/it/support/mod.rs` (every category file reaches it as `crate::support`): `mount` / `mount_sized` (headless, both themes installed), `has`, `count`, `bounds`,
`texts`, `shows`, `text_in(s, name)`, `heard` / `with_role` (the accessibility tree: role, name, disabled,
expanded, hidden), `click(s, name)`, `press`, `type_text`, `step(s, ms)` (the clock), `act(s, || signal.set(..))`.
To drive an instance's state from the test, create the signals inside the mount closure and keep the first ones
with `slot.get_or_init(...)` (a cold rebuild runs the closure again); see the `Rig` in `tests/it/composer.rs`. Assert
what the page promises: timings (`step` to just before and just after), names and roles, focusability, that a
press calls back once, that a state change keeps the footprint (`bounds`).

## Commands

chatcn has one test binary, `it` (`crates/chatcn/tests/it/main.rs`): each category is a module of it
(`tests/it/<category>.rs`, its parts under `tests/it/<category>/`), declared in `main.rs`. Twenty binaries each
linked about 4 GB and swapped a 16 GiB machine (BUILD-RAM); one links once. A new category adds its `mod` line
to `main.rs`; never add a file directly under `tests/`.

```sh
cargo build -p chatcn --all-targets --locked
cargo test -p chatcn --features gallery --test it <category>::   # and the lib tests you touched
GUI_COLD_CHECK=1 cargo test -p chatcn --features gallery --test it <category>::
cargo test -p chatcn --features gallery --test it gallery::       # plain and GUI_COLD_CHECK=1
cargo clippy -p chatcn --all-targets -- -D warnings
rustfmt --edition 2024 <your files>              # never cargo fmt --all
cargo run -p chatcn --features gallery --example gallery                        # the window
cargo run -p chatcn --features gallery --example gallery -- --shots target/chatcn-shots <name> [--dark]
tools/check.sh
```

Look at the shots of your pages beside the preview PNGs before reporting done. Shots go under `target/`, never
`/tmp`. Do not commit; the orchestrator commits after review.
