# Design: gui gaps from the chatcn batches (architect, 2026-12-07)

Five engine-lane tasks were added to the ledger on 2026-12-07 (issue re-review
`docs/m10/issue-review-2026-12-07-{A,B,C,D}.md`). This note holds the contracts that fit an existing pattern
and need no ADR. The decisions are recorded as D242 (§1), D243 (§2) and D244 (§3); §4 is part of D247. The three contracts that change a standing rule have ADRs:

- [ADR-0044](../adr/0044-a-span-that-acts-is-a-node-over-its-text.md) covers GUI-SPAN.
- [ADR-0045](../adr/0045-sticky-is-a-scroll-constraint-the-compositor-applies.md) covers GUI-STICKY, which is
  split out of GUI-FX.
- [ADR-0046](../adr/0046-frame-entries-are-addressed-by-stable-slot.md) covers FRAME-SLOT, which is split out
  of ENGINE-COMMIT.

Every new attribute below follows the K4b rule. It takes a value or a closure (`IntoValue`), and it is bound in
the phase it affects. A closure that reads a signal invalidates only that phase of that node.

---

## 1. GUI-A11Y-SET: busy, sort, key shortcuts, controls, lang

**Goal.** chatcn and shadcn nodes can say they are busy, how they are sorted, which key operates them, what
they control and which language they are in. Today they put this text into labels and descriptions.

**What already exists (an issue correction).** `aria-controls` is already supported:
`Node::<K>::controls` (`crates/gui/src/element.rs:2398`) maps to AccessKit `set_controls`
(`access.rs:176`) and is told only toward shown targets. Issue 451's `aria-controls` half is stale. It is
closed by the callers adopting `controls`, plus one gap: shadcn `Button` does not forward `controls`
(`crates/shadcn/src/button.rs:169` `forward!` list).

**Contract.**

| Attribute | Field | Setter on `Node<K>` (all kinds: Div, Text, TextInput, …) | AccessKit |
|---|---|---|---|
| `aria-busy` | `Announce.busy: bool` | `aria_busy(IntoValue<bool>)` | `set_busy` |
| `aria-sort` | `Announce.sort: Option<SortDirection>` | `aria_sort(IntoValue<Option<SortDirection>>)`; `None` is ARIA `none` and removes it in place | `set_sort_direction` |
| `aria-keyshortcuts` | `Announce.key_shortcuts: Option<String>` | `aria_keyshortcuts(IntoValue<Option<String>>)` | `set_keyboard_shortcut` |
| `lang` | `Semantics.lang: Option<String>` | `lang(IntoValue<Option<String>>)` | `set_language`, inherited (below) |

- Re-export `accesskit::SortDirection` next to `AriaCurrent` (`element.rs:695`).
- `key_shortcuts` uses the ARIA syntax as written (`"Control+Enter"`, space-separated alternatives). gui
  passes it through unchanged and does not parse it. A typed keymap value can convert into it later.
- `lang` is a BCP 47 tag, passed through unchanged. gui does not validate it, does not normalise it and does not
  change shaping with it.
- All four are bound in the **a11y phase**, through `Node::attr` and the GUI-ATTR-LABEL optional-binding
  pattern (`aria_current` at `element.rs:1866` is the template). Callers adopt them in the same task: chatcn
  rows 273, 299, 385, 411, 451, 478, 484, 501, 523, 589, 607, and shadcn table sort headers.
- shadcn `Button`'s `forward!` gains `controls`, `described_by`, `aria_busy`, `aria_sort`,
  `aria_keyshortcuts` and `lang`.

**Delta behaviour (ADR-0021).** `busy`, `sort` and `key_shortcuts` sit in `Announce`. `Inputs` compares
`Announce` as a whole (`access.rs:~1081`, `announce: Cow::Borrowed(&s.announce)`), so a change re-sends that one
node and nothing else. No new diff code is needed.

**`lang` is inherited, and gui resolves the inheritance.** AccessKit adapters read `language` only from the node
itself: UIA Culture (`accesskit_windows-0.35.2/src/node.rs:424`, per text range at `text.rs:438`) and macOS
(`accesskit_macos-0.27.2/src/node.rs:929`). Neither looks at ancestors, and the consumer reads it per text run
(`accesskit_consumer-0.39.2/src/text.rs:1269`). The rules:
- The access walk's `Slot` (`access.rs:377`) gains the effective language, which is the node's own or else the
  parent's. `Slot` is `Copy`, so the tag is interned in a small table on `Accessibility`, and `Slot` holds a
  `u32` id.
- Every node whose effective language is `Some` is sent with `set_language`. That includes text fields'
  `TextRun` children.
- When a node's lang changes, the walk already re-reads children whose slot changed (`access.rs:842`,
  "What its children are read under changed"). So the subtree is re-sent, which is O(subtree) on a lang edit.
  Lang edits are rare user actions, so this is accepted.
- A node with no lang anywhere above it sends none, and the platform default applies.

**Determinism and cold check.** These are pure values in the a11y phase, with no clock and no randomness. The
existing a11y cold comparison covers them once the fields exist. Each attribute needs a scenario that toggles a
bound closure and checks the AccessKit node in both plain and `GUI_COLD_CHECK=1` runs. The lang test must show
that a child `TextRun` carries the inherited tag. Its broken variant (no inheritance) must fail it.

**Failure classes touched.** Only the binding-phase class: a bound value must update in place with no remount,
so setups and unmounts must not rise. No new class.

**Out of scope.**
- Using `lang` for shaping (parley locale, CJK glyph variants). File an issue when a user needs it.
- A per-span lang inside one paragraph.
- Making gui's own announcer honour `aria-busy`. The platform reads `busy`.
- A forced-colors query (issue 412, second half). It stays with POST-RELEASE.

**Files.** `crates/gui/src/element.rs` (fields, setters, re-export), `crates/gui/src/access.rs` (mapping, `Slot`
lang, interner), `crates/gui/src/access/tests.rs`, `crates/shadcn/src/button.rs`, and callers in chatcn and
shadcn (table).

**Verdict: GO.** Cap 3, one round expected.

---

## 2. GUI-INPUT-EVENTS: wheel modifiers, key release and repeat, Scenario modifiers, window keys

**Goal.** An app can zoom on Ctrl/Cmd+wheel, confirm with a held key, test a shift-click, and take a shortcut
anywhere in the window.

**What already exists (an issue correction).** Issue 591 asks for a window-level key handler, and one exists:
`Div::on_window_key` (`element.rs:2098`). It is owned by its node, so it goes away when the node unmounts and
is checked through the owner gate (ADR-0036, `Site::WindowKey`). It runs after the focused chain, Escape and the
floor, and it is never told while blocked below a modal layer (`interact.rs:4083-4093`). chatcn pairwise-vote
should adopt it. The engine has one real defect here: the dispatch scans **every** node's behaviour for each key
that no handler takes (`for (i, b) in frame.behaviour.iter().enumerate()`, `interact.rs:4085`). That is class 13
work, done per key.

**Contract.**

1. **`WheelEvent.modifiers: Modifiers`.** The UI fills it from the held modifier state when it delivers the
   event (`InputState.modifiers`, written by `Input::Modifiers`). The input log already records `mods` lines in
   one ordered stream with wheel lines (ADR-0033), so replay gives the same modifiers. The log format does not
   change. The compositor's routing rule does not change either: a wheel over a node with a wheel handler is
   handed to the UI (`Dispatched::Ui`). A handler that consumes Ctrl+wheel returns `true`, and the container
   does not scroll. Pinch-to-zoom and Shift+wheel horizontal scrolling are out of scope.
2. **`KeyEvent.repeat: bool`.** The platform sent this key again because it is held. `Input::KeyRepeat` is
   removed, and `Input::Key(ev)` carries `ev.repeat` instead. There is no backward compatibility, and
   `route_key(&ev, repeating)` reads `ev.repeat`. The Space-activates-once rule (`interact.rs:4097`) reads the
   flag.
3. **Key release, `Div::on_key_up(f: Fn(&KeyEvent) -> bool)`.**
   - **Log:** `from_winit` stops dropping `ElementState::Released` (`input_log.rs:1669`) and emits
     `Event::KeyUp { key }`. The log grammar gains the line kind `keyup <key>`. The change is additive in v3, and
     old logs still parse. A release has no text.
   - **Window:** a new `Input::KeyUp(KeyEvent)`, with `text: None` and modifiers taken from the held state.
   - **Routing (the DOM keyup rule, GPUI `on_key_up` at `references/zed/crates/gpui/src/elements/div.rs:552`):**
     it goes to the node focused *at the release*, then its ancestors, then the floor's chain, the same chain
     as `finish_key` minus the window listeners. The first handler that returns `true` takes it.
   - **No default actions** on a release. Space still activates on press, so no behaviour changes.
   - **Held keys never stick.** `InputState` keeps the set of logical keys pressed and not released. On
     `Input::Blur` (the window lost focus, so the platform will send no releases) the engine delivers a key-up
     for each held key, in press order, before it cancels the pointers. A key-up for a key not in the set is
     dropped. Example: the press happened before the window had focus.
   - All of this is a pure function of logged events, so replay is deterministic and nothing extra is logged.
   - **Ownership:** the handler belongs to its node and goes through the owner gate (a new
     `Site::KeyUp`, `Answer`, refused in a fork like `key_down`). A node disposed mid-hold simply gets no
     release. That is correct: it is gone.
4. **Window keys indexed.** The frame keeps the indices of nodes that have `window_key` (built where behaviour is
   written, the same as `frame.handles`), and dispatch walks only that list, in paint order. The order of
   several window listeners stays paint order, which is document order. ADR-0046 later turns the list into a
   slot list.
5. **Scenario.** Add these methods:
   - `click_with(x, y, Modifiers)` and `wheel_with(dy, Modifiers)`. Each sends `Input::Modifiers(m)`, then the
     gesture, then restores the previous modifiers, which is the path the window takes. Modifiers are never
     injected into an event struct.
   - `key_up(NamedKey)` and `hold(NamedKey, frames)`. `hold` sends a press, repeats stamped by the scripted
     clock, then a release.

**Failure classes and tests (before code).**
- Re-entry: a `key_up` handler that moves focus. The rest of the chain then resolves against the new frame, as
  `finish_key` already does.
- Disposal mid-flight: the holding node unmounts between press and release.
- Late answer: a release after Blur already synthesized it, which must be dropped.
- A panic in `on_key_up`: the engine stays correct.
- Each of these is a red test first, plus a seeded dispatch-generator edit that interleaves press, repeat,
  release, Blur and modifier changes. Its referee checks that, after any sequence, the held set equals the
  presses minus the releases minus the Blur flush.
- Window-key count: a frame with N plain nodes runs O(listeners) checks on an unhandled key, independent of N.
  Pin this with a visit counter.

**Files.** `crates/gui/src/events.rs`, `window.rs` (Input), `compositor/input_log.rs` (from_winit, grammar,
parse and write), `interact.rs` (route key up, held set, Blur flush, window-key list), `element.rs`
(`on_key_up`, handler slot), `layout/frame.rs` (window-key index), `engine/turn` site, `app.rs` (Scenario,
`route_key`), and the chatcn callers (embedding_map zoom, sensitive-action-gate hold, span-annotator test,
pairwise-vote adopting `on_window_key`).

**Out of scope.**
- Activating a button on Space release, as browsers do.
- Physical key codes on `KeyEvent`.
- Pinch and Shift+wheel mapping.
- Pointer-anchored zoom maths in embedding_map, which is the chatcn port's job.

**Verdict: GO.** Cap 3.

---

## 3. GUI-FX: smooth scroll, non-uniform scale, blur, decorations, dashed borders (sticky split out)

### 3a. Smooth programmatic scroll: `ScrollHandle::glide_to(offset)`

**Rule.**
- **Where it runs.** A glide runs on the **render thread**, as a fling does. `glide_to` puts the target with a
  new generation (`Move::Jump`'s generation, so a fling under way stops, as `commit_state.h` clobbering
  does). The commit carries `Glide { from, to, start, duration }`. `from` is the offset the compositor shows
  when it takes the commit in. `start` is that frame's presentation time.
- **How it moves.** The compositor moves the offset by a pure function of time, the same as `Fling::at`
  (`compositor/scroll.rs:255-300`): exact units, and handed on through `Accepted` like `Flinging`. So the UI
  does no per-frame work, and a steady glide frame has no UI redraw.
- **Curve.** Ease-in-out, with duration chosen by distance as Chromium's programmatic scroll does
  (`references/chromium/cc/animation/scroll_offset_animation_curve.cc:30-75, 200-270`).
- **Retarget.** A later `glide_to` keeps velocity continuous (`UpdateTarget`, `:341`). A later `scroll_to`
  jumps and ends the glide.
- **Cancel.** The reader's own input on that scroller (wheel, drag, scrollbar, keyboard scroll) ends the glide
  at the offset shown, and the input applies from there. This is the fling rule, and Chromium's
  `ScrollAnimationAbort` from input (`cc/input/input_handler.cc:156, 2445`). Input on another scroller does not
  end it.
- **Clamp.** If the content's end moves during the glide, the target is clamped again at each commit. If it
  becomes unreachable, the glide ends at the new end.
- **Reduced motion.** When reduced motion is on (`environment.rs:48`, tracked), `glide_to` is `scroll_to`.

**Determinism.** Glide samples come from presentation times. Those are logged as ADR-0040 `obs` lines and
scripted in Scenario (`clock::script`). Replay therefore reproduces every offset.

**Cold check.** The glide is compositor state, as a fling is. A cold frame reads the committed offset of the
UI's last seen frame (ADR-0032).

**Tests.**
- A glide reaches its target in N scripted frames with 0 UI bindings per frame.
- A wheel mid-glide stops it where it is.
- `scroll_to` mid-glide jumps.
- A retarget does not jump in velocity.
- With reduced motion the call is a jump.
- A seeded scroll-generator edit interleaves `glide_to`, wheel, `scroll_to` and content-end changes. Its
  referee recomputes the expected offset from the logged times.

**Out of scope (file it).** `VirtualList::glide_to_row`. Estimated extents move the target as rows measure, so
it needs list-window retargeting. Until then a virtual list keeps `scroll_to_row`.

### 3b. Non-uniform scale

- `Transform.scale: f32` becomes `scale: (f32, f32)`, with `Convert<(f32, f32)> for f32` so a uniform scale
  still reads `scale(1.1)`. `Pose.scale` becomes `Option<(f32, f32)>`, with the same conversion, and Styled
  gains `scale_x` and `scale_y` setters.
- The matrices are already 2D affine (`[f32; 6]`), and hit testing inverts them, so only construction changes.
  A layered group's rule ("a scale … of what cannot be drawn through it", `gpu/frame.rs:5-11`) is unchanged.
  Non-uniform scale of a shadow or a colour glyph goes through a layer, as rotation does.
- Compositor animation interpolates each axis.
- Callers: chatcn computer-view timeline (424), and the group with issue 516.

### 3c. Blur filter: `Filter::Blur(sigma)` and `Pose.blur`

- `Filter::Blur(f32)` is the CSS `blur(r)`, where r is the standard deviation in logical pixels. A node with a
  filter is already a layered group (`gpu/frame.rs:690`). Its composite (`composite_op`, `gpu/frame.rs:2284`)
  samples the layer through the **existing separable blur passes** that backdrop blur uses (`read.wgsl` `Step`,
  `gpu/contract.rs:262`), at sigma × scale.
- **Region.** The layer's region and its damage rectangle grow by 3σ on each side, which is Chromium's
  `FilterOperations::MapRect` outset (`references/chromium/cc/paint/filter_operations.cc:63`). This is the one geometric change, so blurred pixels are never clipped at
  the old edge, and damage around a blurred group grows as it does for backdrops (`gpu/frame.rs:1718`).
- `Pose.blur: Option<f32>` animates on the compositor. Only the composite changes, so the layer's content is
  kept and a crossfade with blur draws its content once.
- The signature hash covers the sigma (`gpu/frame.rs:1590`).
- Callers: send-button and tool-call glyph swaps (274), the translate toggle (385 second half), and the BLUR
  group (410, 420, 459, 507).

### 3d. Decoration styles and colour; dashed and dotted borders

- **Text decoration.** `ContentStyle` gains `decoration_style: Option<DecorationStyle>` (`Solid`, `Dotted`,
  `Dashed`, `Wavy`) and `decoration_color: Option<Color>`. `TextDecoration` (`style.rs:1142`) carries both. A
  missing colour stays the declaring box's colour, as today.
- **Geometry, following Blink.** Follow `references/chromium/third_party/blink/renderer/core/paint/decoration_line_painter.cc`:
  - Dotted and dashed use the stroke-dash rule at `:84, :398-480`.
  - Wavy uses `WavyParams` and `WavyGeometry` at `:220-300`: a repeated cubic tile, phase-locked to the line
    start so it does not crawl while text is edited.
- **Drawing.** Lines are built as `figure::Path`s, dashed with the existing `Path::dashed`
  (`figure.rs:437`), and stroked through the path pipeline (ADR-0031). A solid line stays the current rect fast
  path.
- **Borders.** `BoxStyle` gains `border_style: BorderStyle` (`Solid`, `Dashed`, `Dotted`), one per box, which
  is what shadcn's `border-dashed` and `border-dotted` need. Per-side styles are out of scope.
  - Follow Blink's `DrawDashedOrDottedBoxSide` and `EnforceDotsAtEndpoints` (`box_border_painter.cc:401, 561`):
    dash = 3w and gap fitted so each side ends on a dash, dots of diameter w, and corners as one dashed path
    along the rounded perimeter.
  - The border path is cached by box size in the chunk, so a steady frame does nothing.
- Callers: drop-zone (336), low-confidence (412), retrieved-chunks and prompt-template (481), and guardrail log
  wavy (524). Span styles take these too, which is the GUI-SPAN decoration half of 561.

**Verdict for GUI-FX.** **GO** for 3a–3d as one task (cap 3), with the order 3b, 3c, 3d, 3a. They share the
paint and compositor files and none of them changes a standing contract. **SPLIT** sticky (issue 300) into
**GUI-STICKY** with
[ADR-0045](../adr/0045-sticky-is-a-scroll-constraint-the-compositor-applies.md). It touches layout output, the
property trees, compositor scroll, both hit-test paths and a11y boxes, and it is larger than the other four
combined. Do not park it. Run it after GUI-FX so the compositor edits do not overlap.

**Files.** `crates/gui/src/scroll.rs`, `compositor/scroll.rs`, `compositor/mod.rs` (commit glide, abort),
`style.rs` (Transform, Filter, BoxStyle, ContentStyle, TextDecoration), `motion.rs` (Pose),
`gpu/frame.rs` (composite blur, region outset, signatures), `gpu/chunks.rs` (dashed border path),
`text/mod.rs` (decoration lines), `styled.rs` (setters), and tests in `gpu/tests.rs` and `compositor/tests.rs`.
Verdict runs only on the demos touched (drop-zone, low-confidence, guardrail, and one blur crossfade).

---

## 4. ENGINE-COMMIT: how 176 and 249 land with the allocation work

Two different costs share the task today:

1. **Steady and animated frame allocations (73, 83, 188, and the allocation half of 249).** These are buffer
   reuse problems with known prior art: GPUI swap-and-clear (`references/zed/crates/gpui/src/window.rs:3883`,
   `scene.rs:68-80`) and Chromium's compositor-only property write (`cc/trees/property_tree.cc:197`). See
   `docs/research-2026-12-05-engine-cost.md` §2. **GO now in ENGINE-COMMIT**:
   - The commit writes into the previous frame's buffers.
   - `tables` keeps `hits`, `scrollers` and `moving` scratch with last record's capacity, and `TableIndex::of`
     sizes its maps.
   - `layout/write.rs` keeps its `VecDeque<LayerTodo>` as retained scratch (188).
   - `rebuild_from`'s `split_off` reuses a retained vector.

   One constraint: new per-node scratch must be keyed by `NodeId`, or by position only within one record pass,
   so FRAME-SLOT does not have to undo it.
2. **The structural walk (176 and the O(n) half of 249).** The cause is the frame's address scheme, not a
   buffer. **SPLIT** it into **FRAME-SLOT** (engine lane, cap 3) under
   [ADR-0046](../adr/0046-frame-entries-are-addressed-by-stable-slot.md). FRAME-SLOT runs after ENGINE-COMMIT
   commits, because both edit `paint.rs`, `compositor/` and `layout/write.rs`. It also absorbs the parked K5's
   "Inserted/Removed/Moved log".
3. **Issue 271** (select options not windowed) is a port-lane change: the select and command families mount
   their options through `virtual_each`. It is not an engine contract. Move it out of ENGINE-COMMIT into a port
   task (engineering-manager to schedule).
