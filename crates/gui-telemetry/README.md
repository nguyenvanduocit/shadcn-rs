# gui-telemetry

Telemetry for gui apps, on by default (D281). An app that runs through `shadcn::run` has it with no code of its own:

```rust
shadcn::run(gui::field::app!(), "My app", |_events| setup(), gui::RunOptions::default());
```

An app that manages telemetry itself attaches it to the window's options and keeps it until the window closes:

```rust
use gui_telemetry::{Config, Telemetry};

let telemetry = Telemetry::start(Config::for_app(gui::field::app!()));
let options = telemetry.attach(gui::RunOptions::default());
let result = gui::run_until_closed("My app", setup, options);
drop(telemetry);
result?;
```

Where the process ends without giving control back to the app (⌘Q and the app menu's Quit on macOS, `gui::run`), nothing
is dropped, so `attach` has telemetry save what it holds just before; the app needs no code for it. It uses
`RunOptions::on_exit`: an observer the app sets before `attach` is called first, one set after `attach` replaces
telemetry's.

That save, and dropping `Telemetry`, wait at most 1 s for the writes and never for the network. They return as soon as
the writes are done; what is not in the spool after 1 s (a stalled disk) is lost if the process ends.

`Config::for_app` keeps the field reports and the spool in the app's per-user data folder (`Library/Application Support`
on macOS, `Library/Caches` on iOS); `Config::new` takes another folder. iOS leaves Caches out of backups and may clear
it when storage is short: reports not yet sent and the day's volume count are then lost.

To opt out, pass `Config::enabled(false)` (with `shadcn::run_with`), or `Config::record_input(false)` to keep the rest
and drop input. `GUI_TELEMETRY=off` switches it off whatever the app asks. A replay (`GUI_REPLAY`) never sends.

## What is sent

It goes to the toolkit's shared Datadog (US1 intake), or to the one whose client token the app gives (see
[The token](#the-token)). Tell your users, and ask them where the law requires it. The shapes below are the ones
`tools/field.py` reads ([fixtures README](../../tools/fixtures/field/README.md), ADR-0051 §4–§7).

Every log carries: `ddsource` (`gui`), `service` (app name), `version`, `commit` (`APP_COMMIT`; these three cut to
100 characters), `session_id` (a random id made per run), `ddtags` (`env:field`, version, OS, CPU architecture, `simulator:true` for an iOS Simulator build, else `false`), `date` (epoch ms), `message`,
`status` and `kind`. The logs are:

- `session`, once per run: `mono0_epoch_ms` (the epoch ms of the session's monotonic 0, which every `*_ns` time counts
  from, as the clocks stood at the start: a system sleep moves it, see RUM below), `os`, `arch`, `cpus`, `displays` (empty until FIELD-PRESENT reports them), `telemetry_version` (the wire
  version, 4), `gui` (`<version> <commit>`: `GUI_COMMIT` when set at build time, else the engine
  checkout's commit in a release build, else `-`), `telemetry` (this crate's
  version), `build` (`debug` or `release`) and `report_folder`: `ok` when the config's folder is there, else the kind of
  error that kept it from being made (`PermissionDenied`), and then no field report is written there.
- `window`, one per 10 s window of session time in which frames ran (windows are aligned to the session start and sent
  while frames flow, never while idle):
  - `rules_version`: the version of the rules that judged its frames (detectors, jank classes, long tasks, perf
    incidents), bumped whenever one changes so a series never mixes two definitions; perf incidents carry it too;
  - `window_index` (session time over 10 s, a plain integer), `t0_ns`, `dur_ns`, `frames` (every frame drawn),
    `frames_dropped` (frames the engine's record pool had no room for), `frames_sent` (frames in the window's
    `frames` logs) and `frames_unsent` (frames left out by the volume share). `presents_sent` and `presents_unsent` count
    whole presents sent and left out by the share. `presents_repeated` counts those that only drew a shown commit
    again, as a playing loop does, and stayed behind (D574, below). `presents_dropped` counts whole presents lost by the feed,
    and `gpu_times_lost` counts GPU timings lost by the engine. `incidents_unsent` counts perf incidents left out
    by the window share;
  - `profile`: what ran in the window, as stacks of page, cause (a signal's name, an input kind and sequence, a
    scroll, a resize, a mount, …), phase, component path and op, each with its count, unchanged count, self time and
    worst time; at most 10 KB before deflate, the stacks with the least self time folded first and counted in
    `profile_folded`;
  - `pages`, keyed by page name: frames, the p50, p95 and max (µs) of each UI phase time, of `ui`, `render`, `gpu`,
    `shown` and `input_to_shown`, jank by class, missed vblanks, and waste (ops, unchanged, self time, wasted time);
  - `names`: the component names, signal names (a signal's label, or the source file, line and column it was made
    at) and page names the profile uses, each sent once per session (`sites`, `names`, `pages`). A site is
    `[id, parent, name, kind, code, at]` (D395): `name` is for display only, `code` (the body's type, label and
    call site, the same in every session of a build) tells sites apart and keys every aggregation, `kind` (the
    body's type name, label and file, no line) is what a perf signature names, `at` is the constructor's call
    site. A name over 256 bytes
    is cut to 256, ending in `…`, and the log counts its cut names in `names_cut`. Names are charged to the window's
    share before frames, as they are needed to decode them: a delta past what the window log holds goes on in further
    `frames` logs of the window with no record, and what still does not fit waits for the next window's share. Names
    are never dropped; the last window, at the stop, sends all that are left;
  - `resident_bytes` and `cpu_us` of the process;
  - `dropped.spool` (logs dropped from a full spool, or found half written at the start), `dropped.cut` (logs that
    could not be kept under the hard stop), `dropped.messages` (inputs or events lost to a full queue),
    `dropped.volume` (logs past the daily cap) and `dropped.volume_frames` (the frames those held), `dropped.rejected`
    (logs the intake refused for good), `dropped.lost_frames` (the frames of logs lost to the spool, a cut or a
    refusal), `dropped.lost_presents` (presents accounted for by a discarded log), `dropped.rum` (RUM events
    discarded before delivery), and `dropped.unreadable` (records that did not decode). A count leaves these counters only when the log
    carrying it is delivered: a window log lost for good gives its counts back, and the next window log carries them,
    so every drawn frame is counted exactly once, as sent, `frames_unsent`, `dropped.volume_frames` or
    `dropped.lost_frames`. Counts not yet sent at the stop are kept in `<folder>/spool/carry` for the next run.
- `frames`, one or more per window, each up to about 48 KB: `window_index`, `frames` and `blob`, the records of every
  UI frame of the window (D310). When they do not all fit the window's share they go in order of interest: a detector
  bit, then jank (a missed vblank or a jank class), then input to shown over 50 ms, then one baseline frame a second,
  then the rest, earliest first within each; the rest are counted in `frames_unsent`. Per frame its 384-byte record (ids, page, causes, input sequence, the 10 UI phase times, shown, GPU and render time,
  input-to-shown, missed vblanks, jank, 38 work counts, detectors and the 8 most written signals' ids) and its
  attribution (up to 256 entries: component, cause, phase, op, counts and times). The worker waits up to 64 frames
  or 1 s (2 s at most) to join the UI measurements (D318 and D319). Each v3 blob scopes its present section to one OS window.
  Each present includes its 64-byte header and the exact input sequence and arrival pairs (D316). Late presents
  can travel in a subsequent window's log.
- `incident`: what the field recorder wrote (panic, abort, hang, fault, slow input, duplicate key): kind, signature,
  phase, component names, source file and line of the toolkit or app, the last frame's numbers, and a hash of the
  installed fonts. Perf incidents carry the detector, `rules_version`, signature, page, frame or present identity, resolved
  attribution, and a blob up to 32 KB with up to eight frames. The worker sends one per signature per session
  minute. A slow scroll gesture points to the present that ended it and the gesture's first input sequence.
  A gesture that ends without a present carries its window and first input sequence.
- `event` carries attributes passed to `Events::event` under `app.<key>`. Setup receives this handle from
  `shadcn::run` or `shadcn::run_with`. An app that owns its telemetry obtains it from `Telemetry::events()`.
- `log` is what an app passes to `Events::log`: a line of its own log or a measurement. `status` is the severity it
  gave (`info`, `warn`, `error`), and the attributes keep their JSON types under `app.<key>`, so numbers can be graphed.
  A program with no window, such as a daemon, can use `Telemetry` for these alone: it needs no `attach`.
- RUM (a separate Datadog product, billed apart): one session per run, one view per page visit, frames whose UI
  and render time reach 50 ms as long tasks, incidents as errors, and input (below). The view uses the page name
  and URL `app://<service>/<page>`. The RUM session ID equals the log session ID. Every RUM event carries its
  session time in `context.mono_ns`, and its `date` is the wall time of that moment: the session's clock stops while
  the system sleeps (macOS), so the UI thread takes a new anchor at the first frame after a jump of more than a
  second, holding from just past the frame before it, and sends it with the record pool's names
  (`gui::profile::NameDelta::Wall`) ahead of the blocks it dates. An event's date is fixed when the event is made, and
  a view's when the visit begins. With no window profiled, the worker samples both clocks at each wake instead. Join
  and order on `mono_ns`; `mono0_epoch_ms` dates the session's first stretch only.

Blobs (`profile`, `blob`) are zlib level 6 then unpadded RFC 1924 base85, one string each. Telemetry version 3
encodes each frames blob as an independent chain of column deltas. The worker chooses frames in interest order
and fits the exact JSON size with at most three encodes per frames log. Nothing here holds typed text, window titles,
clipboard text or panic messages; component, signal and page names are static names from the code. Input, typed text
included, goes out with RUM unless the app switches it off (below). The screen is never sent. Datadog sees the
sender's IP address, as any server does.

### Volume

Every number is in `src/volume.rs` (D310 for the caps, D304 for the intake's limits):

- At most 500 KB (512,000 bytes) of logs per active minute, names and the attributes every log carries included: a
  window and its records take at most a sixth of it, about 85 KB. The window log comes first (its profile within
  10 KB before deflate), followed by its names, perf incidents, and frame and present records in the remaining
  space. A window log goes out only if the worker has records or losses to report.
- Every UI frame's record goes while it fits these shares. A present that only draws a shown commit again goes once a
  second (D574). The others are counted in `presents_repeated`, unless they show an input, end a gesture, never
  reached the screen, took the GPU longer than a frame, or showed more than half a frame later after their target than
  the present before.
  The local trace keeps every present.
- Logs and RUM share 125 MB per install per day. Windows and RUM may use 122,880,000 bytes of it. The last 8 MB are
  for the session log, recorder incidents and the app's own logs and events, so a warning still goes on a day whose
  frames spent the rest (D574). Among pending records the owner admits window profiles first,
  then detector and jank frames, RUM actions/errors/long tasks, RUM views, app events, and ordinary frames.
  An action and its first pending view snapshot share one admission. Subsequent actions pay only their own bytes.
  Drops count in `dropped.volume`, `dropped.volume_frames` and `dropped.rum`. A refused window takes its frames with it. The day's ledger
  (`<folder>/spool/volume`) is read just before a group of logs is admitted and written just after, once for the
  group, so apps of one install share the cap. Admission waits up to 100 ms for an OS lock and replaces the ledger
  atomically. Past that wait, or on a ledger I/O failure, nothing of the group is admitted and its logs count under
  `dropped.volume`.
  Name definitions advance on daily admission. A later window can supply names for earlier records in the
  same session. At close, `dropped.pending_names` counts distinct definitions still awaiting admission.
  This is an upper bound on the number of unresolved referenced IDs. Replay sends the stored definitions
  with their group.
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
intake answers 2xx. A refusal for good (400, 413) drops it, counted. Any other answer leaves it for the next send.
An OS file lock on each group's sidecar gives one live worker the claim while it sends and rewrites the group.
Process exit releases the claim. If the intake accepted a request but the sender died before recording its
acknowledgement, the next send can repeat it. The spool holds 50 MB including `.tmp` files in flight. It evicts
the oldest unclaimed windows first and counts what it evicts. The next start removes stale `.tmp` files and counts
lost groups in `dropped.spool`.

The owner drains the record pool, builds the windows and writes the spool. A second thread batches consecutive
claimed groups for the same intake into one POST and returns its answer to the owner (D322). A retryable failure
leaves every group on the spool. After a multi-group 400 or 413 the owner retries the groups individually and counts
only individual permanent refusals. Frame collection continues during a slow POST. The engine wakes the owner at most four times per active second. App events, transport answers and stop can also wake it. Pending RUM and app events arm the interval deadline (5 s by default). Both threads sleep while idle. On the UI thread each frame uses the engine's lock-free pool write.

A compositor scroll action uses the first scroller it moves, or its latched scroller when the gesture stays at an edge. Its captured profile site resolves through the window's names delta even after unmount (D323). A live element path can also name the target. `dropped.scroll_targets` counts gestures with an unknown site and an empty path.

The intake's addresses are raced (RFC 8305, `src/dial.rs`), so a network whose IPv6 goes nowhere costs 250 ms and not
the request's time. A request may take 60 s. `Config::on_delivery` tells the app of each send that fails, with the
reason, and of the first that works after; without it a failure shows only as a growing spool.

## Recording input

On by default whenever a RUM application is set; `Config::record_input(false)` turns it off. It sends, **unmasked**,
as RUM actions: each click with the components and text under it and its position, each drag with where it started
and ended, each hover of half a second or more with how long it lasted, one action per scroll gesture, and every key
and committed text. The component path is the target. The action carries `input_kind`, `window`, `input_seq`,
`mono_ns`, `frame`, `present_seq`, `shown_ns` and `latency_ms`. A missing join leaves its unavailable fields null.
Scroll actions carry the first input's identity, gesture frame and missed-vblank counts, distance and p95 latency.
Under RUM queue pressure the oldest view snapshots yield to actions, errors and long tasks. View history retains
the most recent 4,096 visits for late input attribution. Input received before the first frame waits for its view.
Only password fields are left out: their typing appears as bullets. This is your users' content. Tell them, and get
their consent where the law requires it, or switch it off.

Telemetry turns on the [field recorder](../../docs/field.md), so reports are also kept in the folder.

## Limits

- A group whose ACK was lost at exit may arrive twice. For frames logs, consumers deduplicate by `(session_id, kind, window_index, digest(blob), digest(names))` so distinct frame batches and name spills survive replay.
- Closing drains the final window and writes pending RUM and app events to the spool. The owner waits up to 100 ms total for a POST already in flight. Newly staged and unacknowledged groups remain for the next start. The spool can contain the input content described above.
- Restart recovery requires a writable spool folder. If a group can only be kept in the in-memory fallback, it lasts until the process exits.
- An app that gives its own `RunOptions::profile` keeps its pool: telemetry then sends no window or frames log.
  Telemetry serves one pool: the first `attach` gets it, a later one runs without records.
- A panic on a thread of the app's own is not recorded.
- The last window, at the stop, sends every name still waiting, past its share if it must, since frames cannot be
  decoded without them. The excess grows with the pending interner entries, including any carried from an earlier
  window. Each name is clipped to 256 UTF-8 bytes, at most 1,536 bytes after JSON escaping, plus its ID, separators
  and the decorated log envelopes. All three interners bound their entry counts (issue 864).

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
