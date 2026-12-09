# D281 telemetry review, round 1

**Verdict: FIX**

## IMPORTANT findings

1. **Default RUM input recording disables the app’s input observer.** `shadcn::run_with` calls `Telemetry::attach` before starting the window. When a client token and RUM application are configured, `attach` replaces `RunOptions::on_input`. The window builds its watcher from that replacement, so an existing app callback stops receiving input simply because the deployment has RUM configured. The same click reached the app observer once with telemetry off and zero times with default telemetry. [Shadcn run wrapper](../../crates/shadcn/src/run.rs#L34), [observer assignment](../../crates/gui-telemetry/src/lib.rs#L291), [window watcher](../../crates/gui/src/app.rs#L2457)
2. **Active telemetry overrides `GUI_FIELD` on migrated callers that leave `RunOptions::field` unset.** Before migration, `gui::run` resolved the field directory from `GUI_FIELD` for the chatcn gallery and blocks. The wrapper now supplies a default `Some(FieldConfig)` before GUI resolves the environment fallback. The repro uses the same field resolver via `gui::offscreen`. It created the requested `GUI_FIELD` directory with telemetry off and created the telemetry directory instead with telemetry active. Existing recording and replay workflows that look in the requested directory lose their reports. The docs caller already passes its environment setting explicitly. [Chatcn caller](../../crates/chatcn/examples/gallery/main.rs#L41), [blocks caller](../../crates/shadcn-blocks/examples/blocks.rs#L16), [telemetry default](../../crates/gui-telemetry/src/lib.rs#L283), [GUI resolver](../../crates/gui/src/field.rs#L118), [window entry points](../../crates/gui/src/app.rs#L2368)
3. **`Config::for_app` can resolve outside the per-user app data folder.** `App::new` accepts any name, and `data_directory` passes it straight to `PathBuf::join`. An absolute name replaces the OS base and a name containing parent components can escape it. The macOS repro with `App::new("/poc-outside-data", "1")` produced `/poc-outside-data/telemetry`. When active, telemetry creates and scans the resolved directory for reports. Keep the default path under the OS base for the public `App` inputs this constructor accepts. [App constructor](../../crates/gui/src/field.rs#L45), [directory resolution](../../crates/gui-telemetry/src/lib.rs#L350), [directory creation](../../crates/gui-telemetry/src/lib.rs#L283), [report scan](../../crates/gui-telemetry/src/worker.rs#L193)

### Repro for findings 1–3

Run the filtered test build first to create the library artifacts. The standalone macOS probe uses those artifacts, sends only to a loopback endpoint and puts its binary and field directories in the agent’s build area for automatic cleanup. The absolute-path check only resolves the path.

```sh
SHADCN_RS_AGENT=TELEMETRY-ON-REVIEW cargo test -p gui-telemetry --test send -- on_by_default for_app off_when nothing_reaches enabled_without
SHADCN_RS_AGENT=TELEMETRY-ON-REVIEW python3 - <<'PY'
source = r'''
use gui::{IntoElement, RunOptions, field::App, observe::InputObserver};
use gui_telemetry::{Config, Telemetry};
use std::{env, path::PathBuf, sync::{Arc, atomic::{AtomicUsize, Ordering}}, thread, time::{Duration, Instant}};
fn click(options: RunOptions) {
    let mut window = gui::offscreen(|| || gui::div().into_element(), options, (100,100), 1., Duration::from_millis(16)).unwrap();
    let until = Instant::now() + Duration::from_secs(10);
    while window.presented().frame == 0 {
        assert!(Instant::now() < until);
        thread::sleep(Duration::from_millis(20));
    }
    window.input(gui::window::Input::MouseDown {x:10.,y:10.});
    window.input(gui::window::Input::MouseUp {x:10.,y:10.});
    thread::sleep(Duration::from_millis(300));
}
fn main() {
    let folder = PathBuf::from(env::var_os("TELEMETRY_REVIEW_FOLDER").unwrap());
    let app = App::new("poc-app", "1");
    let path = Config::for_app(App::new("/poc-outside-data", "1")).directory().to_path_buf();
    println!("absolute app name resolves to {}", path.display());
    let field = folder.join("explicit-field");
    let default = folder.join("telemetry-field");
    let config = Config::new(app, &default).client_token("pubtest").rum_application("test-app").endpoint("http://127.0.0.1:1");
    let seen = Arc::new(AtomicUsize::new(0));
    let count = seen.clone();
    let options = RunOptions::default().on_input(Some(InputObserver::new(move |_| { count.fetch_add(1, Ordering::Relaxed); })));
    let telemetry = Telemetry::start(config.clone().enabled(false));
    click(telemetry.attach(options.clone()));
    println!("off: app received {} inputs; GUI_FIELD exists={}", seen.load(Ordering::Relaxed), field.exists());
    if field.exists() { std::fs::remove_dir_all(&field).unwrap(); }
    seen.store(0, Ordering::Relaxed);
    let telemetry = Telemetry::start(config);
    click(telemetry.attach(options));
    println!("default: app received {} inputs; GUI_FIELD exists={}; telemetry field exists={}", seen.load(Ordering::Relaxed), field.exists(), default.exists());
}
'''
import os, pathlib, subprocess, tempfile
build = pathlib.Path(subprocess.check_output(["tools/bin/target-dir"], text=True).strip())
units = build / "build/debug/build"
with tempfile.TemporaryDirectory(prefix="poc_telemetry_", dir=build) as folder:
    binary = pathlib.Path(folder) / "poc_telemetry"
    command = ["rustc", "--edition=2024", "--crate-name", "poc_telemetry", "-", "-o", str(binary)]
    for name, crate in [("gui", "gui"), ("gui_telemetry", "gui-telemetry")]:
        rlib = next((units / crate).glob(f"*/out/lib{name}-*.rlib"))
        command += ["--extern", f"{name}={rlib}"]
    for out in sorted(units.glob("*/*/out")):
        command += ["-L", f"dependency={out}"]
        if list(out.glob("*.a")):
            command += ["-L", f"native={out}"]
    if subprocess.run(command, input=source, text=True).returncode:
        raise SystemExit(1)
    run_env = dict(os.environ, TELEMETRY_REVIEW_FOLDER=folder, GUI_FIELD=str(pathlib.Path(folder) / "explicit-field"))
    for key in ("GUI_TELEMETRY", "GUI_REPLAY"):
        run_env.pop(key, None)
    subprocess.run([binary], env=run_env, check=True)
PY
```

```text
absolute app name resolves to /poc-outside-data/telemetry
off: app received 1 inputs; GUI_FIELD exists=true
default: app received 0 inputs; GUI_FIELD exists=false; telemetry field exists=true
```

## NITs

- The `shadcn::run` rustdoc lists input alongside token-gated data. Mention that input also requires a RUM application. [Run documentation](../../crates/shadcn/src/run.rs#L7)
- The worker adopts the five-second input cadence when input is configured but no RUM application exists. The attachment already computes whether input is actually observed. [Worker interval](../../crates/gui-telemetry/src/worker.rs#L158), [input gate](../../crates/gui-telemetry/src/lib.rs#L252)

## Other verification

- The five filtered tests in the build command passed. The existing `recorded_input_sends_clicks_and_typing_but_no_password` test also passed.
- Setting `GUI_TELEMETRY=off` and `GUI_REPLAY=-` in separate runs of the active-state test each changed its result to `OffByEnvironment`, as expected. In that state `attach` returns the caller’s options unchanged. An explicitly configured local field recorder remains independent.
- The wrapper holds the telemetry handle through the diverging `gui::run` call. Scenario and screenshot dispatch paths bypass the changed launcher by inspection. The dependency points from shadcn to gui-telemetry to gui. The generic-edge scan reported zero violations.
- Runtime checks were on macOS. The Windows and XDG path branches were inspected only.

## Round 2

**Verdict: PASS**

1. **FIXED — app input observer.** The app received one input with telemetry off and one with default RUM input recording. The wrapper keeps calling the app observer until `tell` reports a panic.
2. **FIXED — `GUI_FIELD` precedence.** With telemetry active and no explicit `RunOptions::field`, the repro created the `GUI_FIELD` directory. The telemetry default directory stayed absent.
3. **FIXED — app directory containment.** On macOS, the original absolute app name resolved under `Library/Application Support` with `_poc-outside-data` as a single component. The folder-name unit test also passed for parent traversal, a Windows path and empty and all-dot names.

I rebuilt the artifacts and ran the four filtered tests below. All passed. I then ran the same Python probe from round 1 against the rebuilt artifacts.

```sh
SHADCN_RS_AGENT=TELEMETRY-ON-REVIEW cargo test -p gui-telemetry --test send -- on_by_default the_apps_input_observer_is_still_told
SHADCN_RS_AGENT=TELEMETRY-ON-REVIEW cargo test -p gui-telemetry --lib -- a_folder_name_stays_one_plain_component gui_field_wins_over_telemetrys_folder
```

```text
absolute app name resolves to /Users/firegroup/Library/Application Support/_poc-outside-data/telemetry
off: app received 1 inputs; GUI_FIELD exists=true
default: app received 1 inputs; GUI_FIELD exists=true; telemetry field exists=false
```

Both round-one NITs were addressed. The launcher docs state the RUM requirement, and `Telemetry::start` clears `record_input` before passing the configuration to the worker when there is no RUM application.
