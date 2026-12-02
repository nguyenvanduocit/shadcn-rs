# APP: what was hard as an app author (2026-11-30)

The MVP sample app, `crates/shadcn/examples/app` (`cargo run -p shadcn --example app`, `-- --smoke` headless).
It is a sidebar shell with three pages. The dashboard has cards, a bar chart, tabs and a context menu. The form
has input, textarea, select, combobox, radio, checkbox, switch, slider and a date picker, with validation and
submit. The data page has a table over 100,000 rows with sort, filter and a row dialog. The header has the account
dropdown and the search button. ⌘K opens the palette, and toasts appear on submit and on palette actions. Each page
and the shell is a `once::component` body. These notes are the input for the post-MVP work. Issue rows are lines of
`docs/issues.tsv`, filed with `guard.py issue APP …`.

APP was parked by D115 (2026-11-30) after round 1 was built. Its review was stopped before any findings, so these
notes are unreviewed. The issue rows were re-homed from S8-*/K7-* to the PORT-<family> tasks (owner shown below).
The app stays untracked as a dogfood fixture for the PORT tasks. Its 16 scenario tests passed plain and with
`GUI_COLD_CHECK=1` on 2026-11-30.

## Ranked by how often it hurt

The count is how many places in `crates/shadcn/examples/app` had to work around it.

1. **Props frozen at the body's one run** (rows 108, 109; PORT-data, PORT-form). Every legacy part takes a plain
   value, so each changing prop needs a `dynamic_view` remount or a `text_bound`. There are 5 remounts:
   `shell.rs:203` (whole sidebar menu per navigation), `shell.rs:231` (breadcrumb), `form.rs:214` (every field's
   errors), `data.rs:279` (dialog body), and `shell.rs:94` (the page itself, which is legitimate). There are 9
   `text_bound` sites, e.g. `dashboard.rs:212`, `data.rs:241`, `data.rs:321`, `form.rs:138`, `form.rs:201`,
   `form.rs:267` and `form.rs:310`. Input's invalid styling cannot follow validation at all: a remount would lose
   focus.
2. **Components cannot be named, or their triggers rename the box** (row 113; PORT-menu, PORT-form). The app wraps
   them in named divs: `form.rs:149` (switch), `form.rs:159` (checkbox), `form.rs:240` (select), `form.rs:280`
   (combobox), `form.rs:329` (date picker). The tests then need a `click_named` helper (`tests.rs:152`, 16 call
   sites) and a `reveal` helper (`tests.rs:133`) that `Scenario` should own.
3. **`label()` does not activate its control** (row 111; PORT-form). It is wired by hand at `form.rs:150`,
   `form.rs:160` and `form.rs:292`, which duplicates each control's write path and ignores `disabled`.
4. **The table has no run-once windowed body** (row 107; PORT-data). `data.rs:219` calls `gui::list::virtual_each`
   directly, the only place the app reaches past shadcn for a widget. The 100,000-row sort and filter run on the UI
   thread (4–9.5 ms); shadcn does not expose `gui::list::Views` to move them off it.
5. **Body arrays need `.into_element()` on every item** (not filed, DX): `dashboard.rs:62-64` and
   `form.rs:243-245`, and every tabs or select body.
6. **⌘K is swallowed while a toast is up** (row 114; PORT-overlay). A user who submits and presses ⌘K gets nothing
   for 4 s. The test waits it out (`tests.rs:327`). There is also no app-level shortcut API: ⌘K is a root
   `on_key_down` (`shell.rs:100`).
7. **The parallel cold check fails on the chart's GPU chunk** (row 115; PORT-content, though the cause is gui's
   chunk runtime). `tests.rs:25` serialises every scenario behind a `Mutex`.
8. **One-off gaps**, one site each:
   - a hand-built date picker, `form.rs:297` (row 110);
   - copied validators, `form.rs:35` and `form.rs:43` (row 112);
   - a chart sized in pixels, `dashboard.rs:116` (row 117);
   - a visible palette header with no `command_dialog` or visually-hidden part, `palette.rs:60` (row 116);
   - menu item labels passed twice (not filed).

## Where the app had to step outside shadcn

Only these places reach past `shadcn::`. All are filed.

- **gui::list::{ListState, virtual_each}** (data page): shadcn's table has no run-once windowed body. See S8-data
  below.
- Layout, text, `Signal`/`Computed`/`TextField`, `dynamic_view`/`show`, `on_key_down` on the root div for ⌘K, and
  `Scenario`. These are shell needs the brief allows.
- No `primitives::` call anywhere. The docs app does call `primitives::visually_hidden` for its palette header; APP
  shows a visible header instead (S8-overlay below).

## Run-once vs legacy

- Run-once components used: **tabs** and **select** (the SLICE ports). They feel right. The value is a `Bind`, the
  body runs once, and the triggers and items are built once.
- Legacy `Part` components inside run-once bodies (ADR-0037 shared mount): sidebar (provider, menu, trigger),
  breadcrumb, card, chart, dialog, command, combobox, popover, calendar, radio_group, slider, switch, checkbox,
  input/textarea, dropdown_menu, context_menu, toaster, field/form parts. They mount and work. The cost is that every
  prop they take is a plain value frozen at the body's one run, so anything that changes needs a `dynamic_view`
  around it (rebuild and remount) or a `text_bound`. That is the single biggest friction. Four of the filed rows
  below are this one problem in different families.

## By family

### S8-data: table, sidebar, breadcrumb

- **Windowed table** (issues.tsv line 107, architectural). `table_body_virtual` wraps the legacy `virtual_list`,
  which reads its window in a render. Built once, it would never scroll. I wrote this instead:
  ```rust
  virtual_each(&list, move || view.with(|v| len(v)), move |p| id_at(p).map_or(u64::MAX, u64::from),
      move |row| data_row(&customer(row.key())).on_click(...))
  ```
  The table parts (`table_row(&tracks, false)`, `table_cell`, `table_head`) compose fine around it. What I expected:
  `shadcn::table_body(rows, key, view)` over a windowed each, with the ARIA row index the legacy one gives. Keying
  by record id was the one non-obvious step. It makes a sort move rows instead of rebuilding them, and the view can
  read its record from `row.key()`.
- **`SidebarMenuButtonProps.is_active: bool`, `breadcrumb_page(title: String)`** (line 108, systemic). The active
  item and the crumb follow the route only through
  `dynamic_view(move || nav.route.get(), |r| menu(nav, *r))`, which rebuilds the whole menu on every navigation.
  Expected: `is_active(move || route.get() == r)`.
- Pleasant: `sidebar_provider().child(sidebar()).child(sidebar_inset())` gave a correct shell layout and a
  collapse trigger at no cost. The collapse is not covered by an APP test.

### S8-form: input, textarea, field, form, checkbox, switch, radio, slider, combobox, date picker

- **Form parts take plain values** (line 109, systemic). `field(orientation, invalid: bool)`,
  `field_error(errors)` and `form_message(Option<&str>)` are fixed at build time. I wrapped every error with
  ```rust
  fn errors<C: FormValue>(f: FormField<C>) -> impl IntoElement {
      dynamic_view(move || f.errors(), |e| field_error(e.clone()))
  }
  ```
  The invalid look (destructive label colour, input ring) cannot follow validation without remounting the input,
  which loses focus mid-typing. So APP shows the messages but not the invalid styling. This is the most visible gap
  for a real form.
- **`label()` is not associated with its control** (line 111, systemic). A press on "Pro", "Accept the terms…" or
  "Send me the newsletter" does nothing unless I write `label(..).on_click(move |_| plan.set(Some(v)))`. That
  duplicates the control's write path, and a disabled control would still be toggled.
- **No date picker** (line 110). I composed popover, trigger button, popover_content and
  `calendar().model(v).on_change(close)` myself, as the docs page does. The trigger button's `width(pct(100))` did
  not fill the field inside `popover_trigger`: a press at the field's centre missed it.
- **No validators** (line 112). I copied `failing(&[(bool, &str)])` and an `is_email` from the docs page.
- **`FormField` itself is good.** It is one handle per field, works over `TextField` and any `Signal<T>`,
  `form_submit(&[&a, &b, …])` checks them all, `form_reset` resets them, and `OnChange::Recheck` gives the "check on
  submit, then on change" behaviour in one constant.
- Switch, Checkbox and SelectRoot have no `named()` (line 113). The tests wrap them in named divs.

### S8-menu: dropdown_menu, context_menu, command

- Triggers rename the box they are given (line 113). `combobox_trigger` names it `combobox-trigger`, and the
  dropdown and context triggers replace the caller's name. Tests need a named box inside or around the trigger.
- `dropdown_menu_item("Profile", MenuItem::default()).on_select(..).child("Profile")`: the label is passed twice
  (once as the item's text value, once as its child). The same holds for context_menu_item. This is DX only, not
  filed.
- Pleasant: `command()` + `command_input` + `command_list(Arc<Vec<CommandSection>>, row).on_select(..)` is a
  complete palette. Filtering, arrow keys, Enter and the empty state all work with no app code. Mounted in a
  dialog, each opening starts with an empty search.

### S8-overlay / K7-overlay: dialog, toaster

- **⌘K is lost while a toast is up and nothing is focused** (line 114, architectural, K7-overlay). The toaster's
  layer is the top layer. gui's key routing sends an unfocused key to the top layer's root, and the app root's
  `on_key_down` is never asked. A real user who submits the form (toast) and presses ⌘K gets nothing for 4 seconds.
  The APP test waits for the toast to go before the second ⌘K and cites the row.
- No visually-hidden part and no `command_dialog` (line 116). The palette shows a visible "Command palette"
  header.
- Pleasant: `dialog().open(signal)` with `dialog_close(button)` and Escape just work. The toast API
  (`toast(..)`, `toast::success/info/error`) is exactly the sonner one.

### S8-content: chart

- **The chart takes pixels** (line 117). `ChartXy { width: 640.0, height: 260.0, … }` cannot fill its card.
- **The chunk cold check fails under parallel tests** (line 115, systemic; really the gui chunk runtime). With
  the cold check on and the default parallel test threads, any test whose frame holds the chart panics in wgpu
  ("gui cold check globals" buffer invalid). `--test-threads=1` always passes. APP serialises its scenarios with a
  `static GPU: Mutex<()>` in `tests.rs`. Remove it to reproduce.

## App-level notes, not filed

- **App shortcut.** There is no app-level shortcut API. ⌘K is `div().on_key_down(..)` on the app root, which works
  because an unfocused key goes to the floor root, apart from the toaster case above.
- **Test helpers.** `Scenario` has `click_text` but no "click the node named X" or "scroll X into view". The tests
  write `click_named` and `reveal` (wheel over the page until a node is inside the window). The form card is taller
  than the 800px window once errors show, and a press below the window hits nothing.
- **Verbose arrays.** Tabs and select bodies return arrays of `.into_element()` calls:
  `[cx.list(..).into_element(), cx.content("a").child(..).into_element()]`. It works, but every item carries the
  conversion.
- **Measured** (release, `--smoke`, 1-min load ~17, so noisy):
  - Making the 100,000 customers on mount takes 31 ms. That is one dropped frame on opening the page.
  - A full sort by name takes 9.5 ms, by amount 3.7 ms. Filtering takes 0.8–1.6 ms, on the UI thread inside a
    `Computed`.
  - Layout takes 2–3 ms and paint 3–5 ms per step. Scrolling builds only the window (fewer than 100 row nodes of
    100,000).
  - The stress demo's off-thread `gui::list::Views` would move the sort off the UI thread. shadcn does not expose it.

## What was pleasant overall

- State made once in the body and handed around as `Copy` handles (`Signal`, `TextField`, `FormField`, `Nav`) reads
  like Solid. No re-render surprises.
- `text_bound(move || …)` covers most reactive text. `dynamic_view` and `show` cover structure.
- Every flow got a Scenario test that reads the real frame. The a11y tree (`gui::access::tree`) gives switch and
  checkbox state without peeking at app signals.

## 0.1 re-check (APP r2)

Round 2, 2026-12-02. The example runs with `cargo run -p shadcn --example app`. The following results supersede the round-one observations above. Issue numbers here are guard IDs.

| Round-one observation | Result on the released API |
|---|---|
| Sidebar, breadcrumb and field props were frozen | **Fixed.** The menu binds active state per route, the breadcrumb binds its title, and field errors, input border and invalid state bind to validation. The form test keeps the same focused email editor as its validation changes. Only the page switch needs a structural view. |
| Row dialog rebuilt its details | **Fixed.** Email, spend and status bind in place to the selected customer. **Still hard, 256.** Modal titles and descriptions accept a text node for a binding. Other plain text children, including counts, seat values, sort arrows and command trigger text, use the ordinary bound text node API. |
| Named wrapper divs | **Fixed in APP.** The switch and checkbox name their control via the class hook. Dropdown and context scenarios hit their caller-named triggers. **Still hard, 251.** The select and combobox tests use the built-in trigger names. The date picker uses its displayed text. This removes the five wrapper divs but leaves a naming gap for pages with multiple controls of a kind. Guard issue 112 was superseded by 251. |
| Scenario click and reveal | **Still hard, 252.** Named control clicks below the fold still require scrolling, locating the bounds and dispatching the click. |
| Labels duplicated activation | **Fixed.** The real form scenario activates the radio, checkbox and switch through their labels. It reads the resulting field errors and accessible toggle states. |
| Windowed table | **Fixed.** The page uses shadcn's keyed `table_body_virtual` and real table parts. **Still hard, 253.** The app creates its customer records at mount and scans or sorts them on the UI thread. Windowing bounds mounted row work. It does not make searching or sorting sublinear. |
| Body arrays and prop literals | **Fixed.** Typed tabs and select parts use scoped builders and finish methods. Public props use constructors and fluent setters. |
| Palette and toaster | **Fixed.** The second shortcut opens the palette while the first command's toast is still present. **Still hard, 254.** Global shortcut registration takes an app-root key handler. |
| GPU mutex | **Fixed before round 2.** Parallel scenarios already used independent renderers. Both suites ran with default test parallelism. |
| Hand-built date picker and validators | **Fixed.** The page uses shadcn's date picker, email, minimum length and predicate checks. The date fixture supplies November 2026 for a repeatable day choice. |
| Fixed-size chart | **Fixed.** The chart takes its card's width and default aspect. |
| Visible palette header | **Fixed.** The dialog builder supplies a hidden accessible header. A separate command-dialog constructor is unnecessary here. |
| Menu item label repeated | **Still hard, 255.** Menus take their typeahead label separately from the rendered row children. |
| Run-once/legacy bridge and old timing samples | **Not applicable.** All pages use released components. The narrow smoke run exercises the flows. Its debug timings are not a new performance baseline. |

### Field recording

Set `GUI_FIELD` to a directory to record a native session with the example's build identity and the default redaction. Normal window close seals the session. The app wiring is three lines of configuration.

**Still hard, 257.** The replay test needs an offscreen window to record native input and an isolated process because replay sets the process clock origin. It obtains click coordinates from the same app in a Scenario, opens Form, types synthetic text and submits. A test-only probe in the submit handler faults only for that typed value in the isolated fixture. The driver waits for the sealed report and requires `Replayed::Reproduced`. Only this synthetic fixture opts into full-content recording.

### APP-MEASURE

Six release rows cover the three-page round trip, one character of input, sorting, filtering, opening and closing a row dialog, and one steady frame. Counts include dispatch and the following frame. The view itself allocates equally at 10,000 and 100,000 records for each query. Across the whole interaction the harness allows a difference below 1,000 allocations for visible-row and rendering differences. The mounted-window scenario separately checks fewer than 100 rows. Allocation **counts** do not bound bytes or time spent scanning records.

Four temporary broken variants were run with `cargo test --locked -p shadcn --example app app_measure -- --ignored --nocapture` and removed:

- Mounting a second shell on the Form route failed with `shell remounted`.
- Binding unrelated display text to the name field changed typing from zero bindings to one.
- Cloning one name for each scanned record changed sort allocations from 23,720 to 113,717 between the two sizes and failed the allocation check.
- Dirtying the dashboard tab during the steady frame ran 74 bindings and failed the zero-binding assertion.

### Round 2 verification

| Command | Result |
|---|---|
| `cargo test --locked -p shadcn --example app` | 18 passed, one ignored measure harness |
| `GUI_COLD_CHECK=1 cargo test --locked -p shadcn --example app` | 18 passed, one ignored |
| `cargo run --locked -p shadcn --example app -- --smoke` | Headless walk completed, exit 0 |
| `cargo test --release --locked -p shadcn --example app app_measure -- --ignored --nocapture` | Six rows, all assertions passed |
| `python3 tools/score.py --measure` | 69 cases, zero regressions, zero failed commands |
| `tools/check.sh` | PASS after correcting checked arithmetic and scoping test-driver I/O lint expectations to the field fixture |

Guard recorded POST-RELEASE issues 251–257. No open issue is owned by APP. The example entry, sources and notes are ready for the orchestrator's review and commit.

## Round 3

The field fixture now observes a private typed panic carrying the actual submitted name. Its isolated child chains a panic hook to the recorder's hook. Recording must deliver exactly one submit probe with the value `Ada`, and the sealed report's first panic must name that probe's source location. Replay must independently deliver the same value at that location and return the recorded incident's signature and exact log line.

I temporarily inserted an unrelated panic at the start of the real submit handler, before validation and the probe. Running `cargo test --locked -p shadcn --example app field_replays -- --nocapture` with that fault during recording exited 101 with `recording did not reach the submit probe`. Enabling it only on replay exited 101 with `replay did not reach the submit probe`. Both runs printed `unrelated button callback`. I removed the injected fault before the final checks.

Reset now restores the slider and newsletter to the defaults used when constructing the form. The form scenario edits both, submits, then presses Reset and reads the visible seat count and accessible switch state. Before the fix, `cargo test --locked -p shadcn --example app form_validates` failed with 26 seats instead of five.

The normal form uses the date picker's current-date default. The November selection scenario supplies its date through the scenario clock. A separate scenario opens the production form on the ordinary scenario clock and checks the displayed month and year. Before the fix, `cargo test --locked -p shadcn --example app picker_opens` failed on the month heading.

| Final command | Result |
|---|---|
| `cargo test --locked -p shadcn --example app` | 18 passed, one ignored measure harness |
| `GUI_COLD_CHECK=1 cargo test --locked -p shadcn --example app` | 18 passed, one ignored |
| `cargo run --locked -p shadcn --example app -- --smoke` | Headless walk completed, exit 0 |
| `python3 tools/score.py --measure` | 69 cases, zero regressions, zero failed commands |
| `tools/check.sh` | PASS, including the workspace build, fmt, clippy, dependency bans and scoreboard |

## APP-SHOW

Acme's grouped sidebar and command palette reach eight product pages. The shell uses sidebar, breadcrumb, separator, buttons, kbd, dropdown menu, command dialog and toaster. Notifications open in a right-hand sheet with six activity items and pagination.

| Page | Workflow and components |
|---|---|
| Dashboard | Revenue and account activity in cards, bar chart, tabs, context menu and badges. |
| Form | Member registration with form, field, label, input, textarea, select, combobox, radio group, checkbox, switch, slider and the popover/calendar date picker. |
| Data | Filter and sort 100,000 customers in a windowed table, then open a row's dialog. |
| Inbox | Resizable mail panes, toggle-group filter, scroll area, avatar, badge, keyboard navigation and kbd, sender hover card, and a reply textarea in an input group with a tooltip on Send. |
| Assistant | Attached ledger, message scroller, messages and bubbles. The replay clock schedules four installments. Spinner, shimmer and skeleton indicate work. A JSON code block shows the result. |
| Analytics | Area and line charts over one million synthetic request durations. Button group selects a window and the menubar changes the mark. The app computes 1,000 peak buckets on mount and displays the maximum of each plotted interval. Native series navigation and display-rate performance remain open. |
| Settings | Light/dark switch and neutral/ocean native select update the shared theme. OTP slots and stepper track pairing. An accordion holds a number field, tags input, digest toggle and range calendar. Revocation requires an alert dialog. |
| Onboarding | Aspect-ratio carousel and progress track the launch steps. An alert identifies the owner's permissions, a questionnaire sets the report audience, and an empty state explains where reports will appear. |

**Components left out.** Accordion covers disclosure, sheet covers the side panel, input OTP covers code entry, and the sidebar and palette cover navigation. These flows do not also instantiate collapsible, drawer, pin input, or navigation menu. The short finance reply has no tool execution trace or timeline markers, so trace and marker are also unused as standalone components.

**Filed with the guard.** The APP-SHOW rows in `docs/issues.tsv` cover the missing chart-series viewport (app-side peak aggregation and interval selection in `workplace.rs`) and the grouped command list's `decorative-row-with-position` diagnostic (`palette.rs:64`, reproduced by the recorder). Both are assigned to POST-RELEASE.

**Verification commands.** From the repository root:

```sh
df -h /Volumes/Build
cargo test --locked -p shadcn --example app
GUI_COLD_CHECK=1 cargo test --locked -p shadcn --example app
cargo run --release --locked -p shadcn --example app -- --smoke
python3 tools/score.py --measure
tools/check.sh
cargo run --release --locked -p shadcn --example app -- --record \
  | ffmpeg -f rawvideo -pix_fmt rgba -s 1920x1200 -r 30 -i - -c:v libx264 -pix_fmt yuv420p -crf 18 target/app-video/app.mp4
```

During development, the telemetry scenario caught controls falling below the plot. Moving them above the plot made them reachable. The streaming scenario also caught a stale item read as the reply appeared. The row now binds its structure to its current item. The first measurement found 1,017 navigation bindings against a ceiling of 969. Giving each route's active state an equality cutoff reduced that count to 963.

**Final run.** Both test modes passed 23 tests, including the original 18. The separate measure test ran under the scoreboard. Smoke visited all eight pages, the 69 measure cases passed with zero regressions, and `tools/check.sh` passed. The recorder and encoder exited 0. `ffprobe` reported 5,534 H.264 frames at 1920×1200 and 30 fps, lasting 3:04.47 in `target/app-video/app.mp4`.

**Still inspection.** Used ffmpeg's `select`, `scale` and `tile` filters on the final encoded video. `target/app-video/app-show-stills.jpg` samples all eight pages and the notification sheet. `target/app-video/app-show-detail.jpg` shows the palette shortcut at 0:31, completed pairing in dark Ocean blue at 2:39.5, and the last carousel panel at 3:00.3. The captions are legible over the sidebar, the pages contain their expected content, and the samples are free of debug overlays.

### Round 2

Three regression tests reproduced the review findings against the round-one app. The other 23 tests passed in that run.

| Finding | Fix and regression evidence |
|---|---|
| Settings showed Neutral after returning from Inbox with Ocean blue active. | The selector reads the shell's installed palette on mount and as it changes. The round-trip scenario selects Ocean blue, visits Inbox, returns to Settings and reads the displayed option. |
| The request axis fell below the viewport. | The chart retains its responsive width and caps its height at 320 logical pixels. The old first tick began at y=895 in an 800-pixel window. The scenario checks both ends of the labelled range on the full series and on the second zoomed interval. |
| Carousel arrows sat below the slide card. | The card fills the aspect-ratio frame and centers its header. The original arrow center was at y=300 while the card ended at y=252. The scenario checks that the arrow centers flank the card horizontally and fall within its vertical bounds in light and dark mode. |

Filed POST-RELEASE issue 261 for the missing pointer option picker in native select. The recorder focuses the control with the pointer and uses ArrowDown to change the theme.

Round-two verification ran the commands above. The app tests passed 26 plain and 26 cold. Smoke visited all eight routes, all 69 measure cases passed with zero regressions, and `tools/check.sh` passed. The release recorder and ffmpeg both exited 0. The replacement `target/app-video/app.mp4` contains 5,534 frames at 1920×1200 and 30 fps (3:04.47).

Inspected the refreshed `app-show-stills.jpg` contact sheet from the encoded video, including all eight pages, the shortcut and the notification sheet. The refreshed `app-show-detail.jpg` shows the full chart baseline with ticks 0k–800k at 2:00.7, the zoomed baseline with ticks 250k–450k at 2:11.3, and both arrows centered beside the dark slide card at 3:00.3.
