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

`Config::for_app` keeps the field reports in the app's per-user data folder; `Config::new` takes another folder.

To opt out, pass `Config::enabled(false)` (with `shadcn::run_with`), or `Config::record_input(false)` to keep the rest
and drop input. `GUI_TELEMETRY=off` switches it off whatever the app asks. A replay (`GUI_REPLAY`) never sends.

## What is sent

It goes to the Datadog (US1 intake) whose client token it is given (see [The token](#the-token)). Tell your users,
and ask them where the law requires it.

- Every log: app name, version and commit (`APP_COMMIT`), a random id made per run, OS and CPU architecture.
- `session`: CPU count, debug or release build.
- `frames`, every 30 s with frames: count; p50, p95 and max of build, layout, paint, vsync and GPU time; frames over
  8.3 ms and 16.7 ms; component setups, bindings, shaped text, layout and paint work, uploaded bytes, node count,
  raster cache bytes, process memory and CPU time.
- `incident`: what the field recorder wrote (panic, abort, hang, fault, slow input, duplicate key): kind, signature,
  phase, component names, source file and line of the toolkit or app, the last frame's numbers, and a hash of the
  installed fonts.
- `event`: what the app passes to `Telemetry::event`.
- RUM (a separate Datadog product, billed apart): one session and view per run, frames over 50 ms as long tasks,
  incidents as errors.

Input, typed text included, goes out with RUM unless the app switches it off (below). The screen is never sent. Window titles,
clipboard text and panic messages are never sent. Datadog sees the sender's IP address, as any server does.

## Recording input

On by default whenever a RUM application is set; `Config::record_input(false)` turns it off. It sends, **unmasked**,
as RUM actions: each click with the components and text under it and its position, each drag with where it started
and ended, each hover of half a second or more with how long it lasted, scrolls, and every key and committed text.
Only password fields are left out: their typing appears as bullets. This is your users' content. Tell them, and get
their consent where the law requires it, or switch it off.

Telemetry turns on the [field recorder](../../docs/field.md), so reports are also kept in the folder.

## Limits

- `gui::run` ends the process when the window closes: the timings since the last send are lost. Incidents are on disk
  and go out on the next run.
- A panic on a thread of the app's own is not recorded.

## The token

No token is in the source. The crate sends with the Datadog client token the app gives (`Config::client_token`), else
the one in `GUI_TELEMETRY_CLIENT_TOKEN` when the app runs, else the one in that variable when the app was built. With
none, nothing is sent (`State::NoToken`). A client token can only send data in. Never pass an API or application key.
RUM events go to the application given by `Config::rum_application` or `GUI_TELEMETRY_RUM_APPLICATION`, with
`Config::rum_token` or `GUI_TELEMETRY_RUM_TOKEN` (the client token otherwise). Without an application no RUM event is
sent and input is not recorded.

To check that logs arrive, set the variables and run `cargo run -p gui-telemetry --example send_check`, then search
`service:gui-telemetry-check` in the logs and in RUM sessions (indexing takes under a minute). Logs of every app that enables telemetry
carry `source:gui`.
