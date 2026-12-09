# gui-telemetry

Telemetry for gui apps, on by default (D281). An app that runs through `shadcn::run` has it with no code of its own:

```rust
shadcn::run(gui::field::app!(), "My app", setup, gui::RunOptions::default());
```

An app that runs `gui::run` itself starts it in two lines:

```rust
use gui_telemetry::{Config, Telemetry};

let telemetry = Telemetry::start(Config::for_app(gui::field::app!()));
let options = telemetry.attach(gui::RunOptions::default());
gui::run("My app", setup, options);
```

`Config::for_app` keeps the field reports and the spool in the app's per-user data folder; `Config::new` takes another
folder.

To opt out, pass `Config::enabled(false)` (with `shadcn::run_with`), or `Config::record_input(false)` to keep the rest
and drop input. `GUI_TELEMETRY=off` switches it off whatever the app asks. A replay (`GUI_REPLAY`) never sends.

## What is sent

It goes to the toolkit's shared Datadog (US1 intake), or to the one whose client token the app gives (see
[The token](#the-token)). Tell your users, and ask them where the law requires it. The shapes below are the ones
`tools/field.py` reads ([fixtures README](../../tools/fixtures/field/README.md), ADR-0051 §4–§7).

Every log carries: `ddsource` (`gui`), `service` (app name), `version`, `commit` (`APP_COMMIT`; these three cut to
100 characters), `session_id` (a random id made per run), `ddtags` (`env:field`, version, OS, CPU architecture), `date` (epoch ms), `message`,
`status` and `kind`. The logs are:

- `session`, once per run: `mono0_epoch_ms` (the epoch ms of the session's monotonic 0, which every `*_ns` time counts
  from), `os`, `arch`, `cpus`, `displays` (empty until FIELD-PRESENT reports them), `telemetry_version` (the wire
  version, 2), `gui` (`<version> <commit>`, the commit `-` when the build names none), `telemetry` (this crate's
  version) and `build` (`debug` or `release`).
- `window`, one per 10 s window of session time in which frames ran (windows are aligned to the session start and sent
  while frames flow, never while idle):
  - `window_index` (session time over 10 s, a plain integer), `t0_ns`, `dur_ns`, `frames` (every frame drawn),
    `frames_dropped` (frames the engine's record pool had no room for), `frames_sent` (frames in the window's
    `frames` logs) and `frames_unsent` (frames left out by the volume share);
  - `profile`: what ran in the window, as stacks of page, cause (a signal's name, an input kind and sequence, a
    scroll, a resize, a mount, …), phase, component path and op, each with its count, unchanged count, self time and
    worst time; at most 10 KB before deflate, the stacks with the least self time folded first and counted in
    `profile_folded`;
  - `pages`, keyed by page name: frames, the p50, p95 and max (µs) of each UI phase time, of `ui`, `render`, `gpu`,
    `shown` and `input_to_shown`, jank by class, missed vblanks, and waste (ops, unchanged, self time, wasted time);
  - `names`: the component names, signal names (a signal's label, or the source file, line and column it was made
    at) and page names the profile uses, each sent once per session (`sites`, `names`, `pages`). A name over 256 bytes
    is cut to 256, ending in `…`, and the log counts its cut names in `names_cut`. Names are charged to the window's
    share before frames, as they are needed to decode them: a delta past what the window log holds goes on in further
    `frames` logs of the window with no record, and what still does not fit waits for the next window's share. Names
    are never dropped; the last window, at the stop, sends all that are left;
  - `resident_bytes` and `cpu_us` of the process;
  - `dropped.spool` (logs dropped from a full spool, or found half written at the start), `dropped.cut` (logs that
    could not be kept under the hard stop), `dropped.messages` (inputs or events lost to a full queue),
    `dropped.volume` (logs past the daily cap) and `dropped.volume_frames` (the frames those held), `dropped.rejected`
    (logs the intake refused for good), `dropped.lost_frames` (the frames of logs lost to the spool, a cut or a
    refusal), `dropped.unreadable` (records that did not decode). A count leaves these counters only when the log
    carrying it is delivered: a window log lost for good gives its counts back, and the next window log carries them,
    so every drawn frame is counted exactly once, as sent, `frames_unsent`, `dropped.volume_frames` or
    `dropped.lost_frames`. Counts not yet sent at the stop are kept in `<folder>/spool/carry` for the next run.
- `frames`, one or more per window, each up to about 48 KB: `window_index`, `frames` and `blob`, the records of every
  UI frame of the window (D310). When they do not all fit the window's share they go in order of interest: a detector
  bit, then jank (a missed vblank or a jank class), then input to shown over 50 ms, then one baseline frame a second,
  then the rest, earliest first within each; the rest are counted in `frames_unsent`. Per frame its 384-byte record (ids, page, causes, input sequence, the 10 UI phase times, shown, GPU and render time,
  input-to-shown, missed vblanks, jank, 38 work counts, detectors and the 8 most written signals' ids) and its
  attribution (up to 256 entries: component, cause, phase, op, counts and times).
- `incident`: what the field recorder wrote (panic, abort, hang, fault, slow input, duplicate key): kind, signature,
  phase, component names, source file and line of the toolkit or app, the last frame's numbers, and a hash of the
  installed fonts.
- `event`: what the app passes to `Telemetry::event`, under `app.<key>`.
- RUM (a separate Datadog product, billed apart): one session and view per run, frames whose UI and render time reach
  50 ms as long tasks, incidents as errors, and input (below).

Blobs (`profile`, `blob`) are zlib then base64, one string each. Nothing here holds typed text, window titles,
clipboard text or panic messages; component, signal and page names are static names from the code. Input, typed text
included, goes out with RUM unless the app switches it off (below). The screen is never sent. Datadog sees the
sender's IP address, as any server does.

### Volume

Every number is in `src/volume.rs` (D310 for the caps, D304 for the intake's limits):

- At most 500 KB (512,000 bytes) of logs per active minute, names and the attributes every log carries included: a
  window and its `frames` logs take at most a sixth of it, about 85 KB, the window log first (its profile within 10 KB
  before deflate), then its names, then frames in what is left. Nothing while idle: a window goes only when frames ran
  in it.
- At most 125 MB of logs per install per day, every kind counted; past it they are dropped and counted
  (`dropped.volume`, `dropped.volume_frames`). A window log refused takes its `frames` logs with it. The day's ledger
  (`<folder>/spool/volume`) is read just before each log is admitted and written just after, so apps of one install
  share the cap; two running at once can still overspend it when their admissions race, by at most one window's share
  per extra app.
- Measured (`cargo test -p gui-telemetry --lib measure -- --nocapture`, a minute at 120 Hz replaying 120 distinct
  frames the engine recorded, logs as sent; the frames' own times vary between runs): frames drawn with no change,
  about 293 KB, every frame sent; a 10,000-row list scrolling every frame, 500 KB, about 6,500 of 7,200 frames sent; a
  38-row data view refreshed every frame (App Data's shape), 500 KB, about 5,200 of 7,200 sent. An app redraws only
  on a change, so a real minute is far below these.
- No log reaches 1,000,000 bytes of JSON: past about 1 MiB the intake answers 202 and drops the log's attributes. A log
  that would is cut (its largest attribute, never a key) and carries `cut`, the bytes removed. A `frames` log that
  would is dropped whole, as is a log whose keys alone pass the limit, counted in `dropped.cut`.
- A request holds at most 5 MB of uncompressed JSON and 1,000 logs, and goes `Content-Encoding: deflate`.

### Delivery

Every log is written to `<folder>/spool/` before it is sent (to a `.tmp` file, then renamed) and deleted once the
intake answers 2xx; only a 2xx takes a log. A refusal for good (400, 413) drops it, counted; any other answer, or none,
leaves it for the next send. When a request takes the first logs of a spooled file, the file is rewritten with only
the rest, so no log is sent twice. What is left goes out with the next send or the next run, so a run that ends before
it sent, or while it sent, loses nothing it had spooled. The spool holds 50 MB, `.tmp` files in flight included; the
oldest windows go first, counted. A `.tmp` file left by a run that ended mid-write is removed at the next start and
its logs counted in `dropped.spool`.

Telemetry runs one thread, which wakes only for work (D311): while the window's record pool is open, when the engine
wakes it (at most 4 times an active second, D300) or an app event or the stop does; otherwise for an event, an input
or the field recorder's folder. An input does not wake it on its own: the frame it causes does. RUM events and app
events wait at most `Config::interval` (5 s): while it holds them its wait ends at that deadline (D313). A failed send
waits for the next wake; no timer runs while nothing is held, so an idle app wakes nothing. The stop ends any wait,
drains the pool once more and sends the open window. The UI thread does nothing for telemetry on a frame but the engine's
lock-free write into the pool.

## Recording input

On by default whenever a RUM application is set; `Config::record_input(false)` turns it off. It sends, **unmasked**,
as RUM actions: each click with the components and text under it and its position, each drag with where it started
and ended, each hover of half a second or more with how long it lasted, scrolls, and every key and committed text.
Only password fields are left out: their typing appears as bullets. This is your users' content. Tell them, and get
their consent where the law requires it, or switch it off.

Telemetry turns on the [field recorder](../../docs/field.md), so reports are also kept in the folder.

## Limits

- `gui::run` ends the process when the window closes: the window still open then (at most its last 10 s) is lost, and
  so are RUM events and app events not yet sent. What was spooled goes out on the next run, incidents included.
- An app that gives its own `RunOptions::profile` keeps its pool: telemetry then sends no window or frames log.
  Telemetry serves one pool: the first `attach` gets it, a later one runs without records.
- A panic on a thread of the app's own is not recorded.
- Two apps running at once on one telemetry folder can each send the other's spooled logs, so a log may arrive twice
  (issue 862).
- The last window, at the stop, sends every name still waiting, past its share if it must, since frames cannot be
  decoded without them. The excess is at most 256 B per name made since the previous window closed (issue 864).

## The token

A shared client token is built in (`SHARED_CLIENT_TOKEN`, with the RUM application `SHARED_RUM_APPLICATION`, named
`gui-telemetry` in Datadog): every app built on the toolkit sends its field data there by default, to improve the
toolkit. It is public on purpose; a client token can only send data in. Never put an API or application key here.

The crate sends with the client token the app gives (`Config::client_token`), else the one in
`GUI_TELEMETRY_CLIENT_TOKEN` when the app runs, else the one in that variable when the app was built, else the shared
one. An empty token sends nothing (`State::NoToken`). RUM events go to the application given by
`Config::rum_application` or `GUI_TELEMETRY_RUM_APPLICATION`, else the shared one, with `Config::rum_token` or
`GUI_TELEMETRY_RUM_TOKEN` (the client token otherwise); the shared application always takes the shared token.
`Config::rum_application("")` sends no RUM event and records no input.

To check that logs arrive, set the variables and run `cargo run -p gui-telemetry --example send_check`, then search
`service:gui-telemetry-check` in the logs and in RUM sessions (indexing takes under a minute). Logs of every app that enables telemetry
carry `source:gui`.

To check what the investigator makes of them without Datadog, run
`cargo test -p gui-telemetry --test intake the_investigator_reads_what_the_sender_sent -- --nocapture`: a scenario
sends through a local intake stub into `field-cache/gui-telemetry-send-a/`, and `tools/field.py sessions`, `explain`
and `rank` read it.
