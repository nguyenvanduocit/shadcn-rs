# GUI-ATTR-LABEL round 1

Issue 191 passes through the retained table-row caller. A bound property can now
move from true to false to absent on the same AccessKit node. A tree item losing
its branch state sends a delta with expanded absent. The attribute cache already
compared options and emitted updated nodes, so the change is confined to the
setter boundary and the button forwarding signatures.

## Hunks for staging

- `crates/gui/src/element.rs` adds the `Convert<Option<Toggled>>` implementations
  for bool and Option<bool>. The setters `Node::aria_selected` and
  `Node::aria_expanded` write Option<bool> directly. `Node::aria_checked`
  writes Option<Toggled>, retaining mixed state. `Node::aria_pressed` delegates
  to it so the two names share one binding. Use a typed absent value such as
  `None::<bool>` for a standalone checked/pressed setter where Rust cannot
  otherwise infer bool versus Toggled.
- `crates/shadcn/src/button.rs` updates the signatures of the three existing
  forwarding methods, aria_checked, aria_selected and aria_expanded.
- `crates/gui/tests/attr_label.rs` contains the failure-class tests and a
  seeded property-presence generator. It compares delivered deltas against a
  freshly laid-out tree built with fixed setters, omitting each absent property.

The initial runtime probes observed Some(false) after a panic and no removal
delta when false should have become absent. The original PORT-data acceptance
command initially stopped during an unrelated accordion compilation. After
PORT-data updated the row caller, the real acceptance test passed plain and
cold. All three new scenarios and all 30 existing access::bound tests passed
in both modes. Targeted Clippy passed with warnings denied.

## Label activation (issue 192)

Use `label.label_for(control_ref)` and `control.node_ref(control_ref)`.
`labelled_by` supplies the accessible name independently. The label activates
the first live carrier of the control ref. PORT-form's radio-label flow passes
plain and cold, including a nested button, a disabled group and a replaced radio.

The stale-target repro recorded which control's composed click handler ran.
When the label replaced control 0 with control 1 during its own click, the
original implementation recorded `[0]`. The refreshed dispatch records `[1]`.
Disabling the next replacement adds no click. An unavailable replacement
receives focus and its click counter stays unchanged.

### Hunks for staging

- `element.rs` adds `Handlers::label_for` and the `Node::label_for` setter.
- In `interact.rs`, `click_target` recognizes the association and
  `InputState::focus_on_press` defers label focus until a completed press.
  `Pointer`, `Pointer::new`, and `InputState::hover_at` retain whether the mouse
  moved past drag slop, including a drag that returned to its starting point.
  `on_control` accepts the ancestry iterator. `press_primary` and `contact_moved`
  pass the existing chain through it.
- `InputState::release` checks both ends of the press for an interactive
  descendant or the associated control. `activate_label` resolves the ref
  through the frame's carrier index, applies visibility, layer and availability
  checks, and uses the ordinary focus and press routines. The scenarios cover
  checkboxes, switches and radios, both declaration orders, and up to 1,000
  unrelated siblings.
- `Outcome`, its constructors and `merge` carry the original label identity
  when its click callback ran. `InputState::finish_label_click` revalidates it
  on the refreshed frame. `mouse_up` and `touch` are crate-private so callers
  route those events through the pipeline that finishes the default action.
- The approved `app.rs` hunk is immediately after the input match in
  `Pipeline::route`. It refreshes after the label handler and resumes
  activation before recording the input cause.
- `crates/gui/tests/attr_label.rs` adds three label scenarios alongside the
  optional-attribute tests and generator.

## Current page or step (issue 193)

`Node::aria_current` in `crates/gui/src/element.rs` accepts
`IntoValue<Option<AriaCurrent>, M>` and writes the option directly.
A caller can clear the property on a retained node. An explicitly supplied
`AriaCurrent::False` remains representable. PORT-data owns the pagination
and Stepper callers and the `Stepper::trigger_labelled` signature.

## Accessible names (issue 198)

`Node::aria_label` in `crates/gui/src/element.rs` accepts
`IntoValue<Option<String>, M>`. A conversion for borrowed text preserves
string literals and borrowed strings. An empty name and an absent name
remain distinct. The only additional styled-button hunk is the
`aria_label` forwarding signature in `crates/shadcn/src/button.rs`.
PORT-form owns the slider and OTP callers and the `Combobox::trigger` signature.

### Separate tabs hunk for staging

In `crates/shadcn/src/tabs.rs`, stage only the body of
`TabsListCx::trigger_with`. It still requires a string name for an icon-only
trigger. A fixed name goes through the fixed setter, and a bound name retains
its reader. The `trigger_look` styling hunk belongs to S9C.

## Generator coverage for 193 and 198

Both optional inputs failed to compile against the previous setters.
In `crates/gui/tests/attr_label.rs`, `scene` binds the current state and the
name independently. `generated_presence_edits_match_a_cold_accessibility_tree`
applies 48 edits per seed to the boolean states, current value or name.
It applies each delivered AccessKit delta to the original node IDs, then compares
all six properties with `cold`, a fresh tree that omits each absent setter.
The referee distinguishes absence from an explicit false current state and
from an empty label.

## Verification

All six engine scenarios, 75 interaction tests, 30 accessibility binding
tests and both original port repros passed plain and with `GUI_COLD_CHECK=1`.
Workspace `cargo check --locked`, targeted Clippy with warnings denied, and
formatting checks passed.

All four issue 193/198 repros passed individually in both modes.

- `structure::pagination_clamps_a_page_written_out_of_range_when_asked`
- `structure::pagination_a11y`
- `form_controls::a_screen_reader_is_told_a_stepper_and_its_status`
- `form_controls::a_mounted_thumb_loses_its_range_name_when_the_other_thumb_leaves`
  (run with `--include-ignored --exact`, one executed test in each mode).

The two slice tests exercising `trigger_with` passed plain and cold,
including the bound name on the icon-only tab after a keyed permutation.
The existing PIN and OTP accessibility scenario also passed both ways.

The initial shared measure run returned exit 1. All commands completed across 52
cases. The two regressions were `text_input_mode/lock-0` and
`text_input_mode/lock-1000`, each from zero to one binding. The concurrent
BIND-COUNT change counts the read-only closure in `PhaseBinding::evaluate`.
The text-input harness now expects one evaluation at both sizes. Setups and
unmounts stayed at zero. Under D140 the orchestrator assigned the updated
baseline to BIND-COUNT.

After the port forwarders compiled, a second complete 52-case run showed one
additional binding for each of `overlay/dialog-open` (12 to 13), `menu/open`
and `menu/submenu` (21 to 22). The BIND-COUNT report attributes these to the
dialog's layer policy and the two panels' deferred positions when each opens.
[D140 measurement breakdown](bind-count-r1-report.md)

The final `python3 tools/score.py --measure` against the recorded D140
baseline exited 0. All 52 cases ran with zero regressions and zero failed commands.

## Round 2

All four issue 192 repros failed before the fix, both plain and cold. A control
that disabled itself during focus received one click. A nested spin button
sent its click to the associated control. A wrapper handler missed the click,
and a label nested inside its own checkbox swallowed both focus and activation.
The generated comparison also failed on seed 0, where a focusable descendant
inside the label should have reached the control's wrapper.

- In `interact.rs`, `click_target` checks the press origins while searching
  for a handler. An ineligible label lets the search continue. `focus_on_press`
  uses the same origin check so an enclosing checkbox can take focus.
- `interactive` recognizes focusable nodes, click and key-down handlers, text
  fields and control roles. Both `label_origin` and the drag guard `on_control`
  use it. Drags now recognize enabled keyboard-only controls such as spin
  buttons. Disabled and unavailable controls retain the existing drag policy,
  including the existing selection rule for text fields.
- `Pipeline::route` refreshes after the label callback. `focus_label_control`
  resolves the current ref and uses ordinary pointer focus. The pipeline
  refreshes again after focus callbacks. `finish_label_click` revalidates the
  focused carrier by node ID, visibility, availability and layer, then uses
  the direct release path's `click_target` and `click_at`. A wrapper receives
  one click at the control's centre. The debug log records both handlers when
  the label also handles the click.
- A bare label that forwards from a clickable row consumes that activation.
  The row receives no second click, as specified by the single-target rule.
- In `attr_label.rs`, four regression cases and a seeded generator compare
  callback order and count, focus, and disabled state against a direct pointer
  click in a freshly mounted scene. Each seed edits the retained scene twelve
  times, varying nesting, interactive descendants, wrapper handlers and
  disabling the carrier during focus. For an interactive descendant the
  reference clicks the descendant itself. Extending the role-only cases
  caught an omitted color well on seed 3, plain and cold. The shared predicate
  covers color wells, scrollbars and disclosure controls as well.

All 11 `attr_label` scenarios, 75 interaction tests, 52 accessibility tests
and the PORT-form radio-label flow passed plain and with `GUI_COLD_CHECK=1`.
Workspace `cargo check --locked`, the targeted GUI Clippy run with warnings
denied, and formatting checks passed.
The final `python3 tools/score.py --measure` ran all 52 cases with zero
regressions and zero failed commands.
