# Input events and scoped window keys

The GUI input dispatcher owns delivery. At the input rate, scrolling must
continue when the wheel handler declines, a consumed wheel must leave scroll
offsets alone, and release and shortcut order must replay from the same log.
An unhandled key on a large frame pays for the focused path and the registered
window listeners. The target workload includes virtualized lists with millions
of records and windows that lay out many ordinary nodes.

- FerroUI reads the wheel's modifiers and its position in the receiving
  control, then marks the event handled when zoom is enabled. A plain wheel
  continues to normal scrolling.
  `references/ferroui/src/FerroUI.Controls/presenters/scroll_content_presenter.rs:215-243`.
  Its test drives both branches at a known anchor.
  `references/ferroui/src/FerroUI.Controls/scroll_viewer_zoom_tests.rs:119-139`.
  The same code consumes Ctrl+wheel even when a logical-scroll subscription
  prevents zoom or the delta is zero. GUI leaves that decision to the handler.
- GPUI builds its key dispatch route from current focus using the rendered
  frame, then walks it in bubble order until a listener stops propagation.
  `references/zed/crates/gpui/src/window.rs:6493-6499`,
  `references/zed/crates/gpui/src/window.rs:6752-6781`.
  A Div's key-up registration runs in that phase.
  `references/zed/crates/gpui/src/elements/div.rs:552-561`.
  GPUI resolves key bindings by context off that same path
  (`references/zed/crates/gpui/src/window.rs:6584-6588`) and has separate
  keystroke observers/interceptors
  (`references/zed/crates/gpui/src/window.rs:6560-6566`).
  A focus change can send release to a different node. The current-frame
  route alone also cannot synthesize releases when the platform stops sending
  events.
- Alacritty separates down and release before key binding dispatch and uses the
  native repeat bit. Releases can be suppressed by IME, search, hints or the
  terminal mode. Its focus event updates terminal focus, cursor and IME
  without flushing outstanding releases.
  `references/alacritty/alacritty/src/input/keyboard.rs:21-39,251-277,333-346`,
  `references/alacritty/alacritty/src/event.rs:1985-2003`.

D243 takes the focus-at-release route and keeps GUI's layer floor and owner
gate. A press-ordered held set makes the window blur flush deterministic,
even if the platform subsequently sends a duplicate release. Frame-local
window listeners run in paint order through the existing modal barrier.
Modifier changes and wheel samples already travel in the same ordered
stream. Adding key-up lines gives replay the input needed to reconstruct the
held set. The platform adapter pairs by physical key and device before
recording, so Shift+A down, Shift up, and a up log a release of A. The
pairing table clears on blur. Physical identity is private to the adapter.
Winit constructs its key-up event from the modifiers at release time
(`references/winit/winit-appkit/src/view.rs:535-554`,
`references/winit/winit-appkit/src/event.rs:82-137`).
