//! What reaches the intake, from a real (offscreen) window to a local HTTP server.

#![expect(clippy::unwrap_used, reason = "a failed step is a failed test")]

#[path = "support/frames.rs"]
mod frame_wire;
mod support;

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use gui::{IntoElement, Styled};
use gui_telemetry::{Config, State, Telemetry};

const APP: gui::field::App = gui::field::App::new("my-app", "2.1.0");

/// A local intake that accepts everything; returns its URL and the requests it got.
fn intake() -> (String, Arc<Mutex<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/api/v2", listener.local_addr().unwrap());
    let got = Arc::new(Mutex::new(String::new()));
    let sink = Arc::clone(&got);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut reader = BufReader::new(stream.unwrap());
            let mut head = String::new();
            let mut length = 0;
            let mut deflated = false;
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
                    break;
                }
                let lower = line.to_ascii_lowercase();
                if let Some(n) = lower.strip_prefix("content-length:") {
                    length = n.trim().parse().unwrap();
                }
                deflated |= lower.starts_with("content-encoding:") && lower.contains("deflate");
                head.push_str(&line);
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            if deflated {
                body = miniz_oxide::inflate::decompress_to_vec_zlib(&body).unwrap();
            }
            let mut all = sink.lock().unwrap_or_else(PoisonError::into_inner);
            all.push_str(&head);
            all.push_str(&String::from_utf8_lossy(&body));
            all.push('\n');
            drop(all);
            reader
                .get_mut()
                .write_all(b"HTTP/1.1 202 Accepted\r\ncontent-length: 0\r\nconnection: close\r\n\r\n")
                .unwrap();
        }
    });
    (url, got)
}

/// A fresh folder under this build's own temporary directory.
fn folder(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("telemetry-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn config(url: &str, name: &str) -> Config {
    Config::new(APP, folder(name))
        .client_token("pubtest")
        .rum_application("test-app")
        .endpoint(url)
        .interval(Duration::from_millis(50))
}

/// A short offscreen window that draws, is clicked and typed into.
fn use_a_window(options: gui::RunOptions) {
    use gui::window::Input;
    let mut window = gui::offscreen(
        || {
            let name = gui::TextField::new("");
            move || {
                gui::div()
                    .width(100.)
                    .height(100.)
                    .child(gui::text_input(&name).width(80.).height(30.))
                    .into_element()
            }
        },
        options,
        (100, 100),
        1.,
        Duration::from_millis(16),
    )
    .unwrap();
    let until = Instant::now().checked_add(Duration::from_secs(10)).unwrap();
    while window.presented().frame == 0 {
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(20));
    }
    window.input(Input::MouseDown { x: 10., y: 10. });
    window.input(Input::MouseUp { x: 10., y: 10. });
    window.input(Input::Key(gui::KeyEvent::for_test(
        gui::Key::Character("a".into()),
        Some("a".to_owned()),
        gui::Modifiers::default(),
    )));
    std::thread::sleep(Duration::from_millis(300));
}

/// D281: a config the app only names is on, input recording included.
#[test]
fn on_by_default_with_input() {
    let telemetry = Telemetry::start(config("http://127.0.0.1:1", "default"));
    assert_eq!(telemetry.state(), State::Active);
    let options = telemetry.attach(gui::RunOptions::default());
    assert!(options.profile.is_some() && options.on_input.is_some() && options.field.is_some());
}

/// Recording input by default must not take the app's own input observer away.
#[test]
fn the_apps_input_observer_is_still_told() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let telemetry = Telemetry::start(config("http://127.0.0.1:1", "app-input"));
    assert_eq!(telemetry.state(), State::Active);
    let seen = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&seen);
    let options = gui::RunOptions::default().on_input(Some(gui::observe::InputObserver::new(move |_| {
        counted.fetch_add(1, Ordering::Relaxed);
    })));
    use_a_window(telemetry.attach(options));
    assert!(seen.load(Ordering::Relaxed) > 0, "the app's observer was replaced");
}

/// The default folder is the app's own, under the per-user data folder.
#[test]
fn for_app_keeps_reports_in_the_apps_data_folder() {
    // Not started: attaching would make the folder in the real data folder.
    let directory = Config::for_app(APP).directory().to_path_buf();
    assert!(directory.ends_with("my-app/telemetry"), "{}", directory.display());
    assert!(directory.is_absolute(), "{}", directory.display());
}

/// Issue 1245: iPhones ran for weeks without a field report, and nothing they sent said so.
#[test]
fn the_session_log_says_whether_its_report_folder_could_be_made() {
    let (url, got) = intake();
    let file = folder("no-folder").join("a-file");
    std::fs::write(&file, b"where the folder would go").unwrap();
    let blocked = Config::new(APP, file.join("telemetry"))
        .client_token("pubtest")
        .endpoint(&url);
    for (config, wanted) in [(blocked, "NotADirectory"), (config(&url, "a-folder"), "ok")] {
        let telemetry = Telemetry::start(config);
        let wanted = format!("\"report_folder\":\"{wanted}\"");
        let until = Instant::now().checked_add(Duration::from_secs(20)).unwrap();
        loop {
            let all = got.lock().unwrap_or_else(PoisonError::into_inner).clone();
            if all.contains(&wanted) {
                break;
            }
            assert!(Instant::now() < until, "no {wanted}: {all}");
            std::thread::sleep(Duration::from_millis(20));
        }
        drop(telemetry);
    }
}

#[test]
fn off_when_the_app_switches_it_off() {
    let telemetry = Telemetry::start(config("http://127.0.0.1:1", "off").enabled(false));
    assert_eq!(telemetry.state(), State::Off);
    assert_eq!(telemetry.attach(gui::RunOptions::default()), gui::RunOptions::default());
}

/// With a token, an intake and input recording, but switched off by the app: no request at all.
#[test]
fn nothing_reaches_the_intake_when_the_app_switches_it_off() {
    let (url, got) = intake();
    let telemetry = Telemetry::start(config(&url, "not-enabled").enabled(false));
    assert_eq!(telemetry.state(), State::Off);
    let options = telemetry.attach(gui::RunOptions::default());
    assert!(options.profile.is_none() && options.on_input.is_none() && options.field.is_none());
    telemetry.events().event("opened", &[("page", "home")]);
    use_a_window(options);
    drop(telemetry);
    std::thread::sleep(Duration::from_millis(200));
    let all = got.lock().unwrap_or_else(PoisonError::into_inner).clone();
    assert!(all.is_empty(), "sent while off: {all}");
}

#[test]
fn events_are_empty_when_disabled_by_environment() {
    const NAME: &str = "events_are_empty_when_disabled_by_environment";
    if std::env::var_os("FIELD_ACCEPT_OFF_CHILD").is_none() {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", NAME])
            .env("FIELD_ACCEPT_OFF_CHILD", "1")
            .env("GUI_TELEMETRY", "off")
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }
    let (url, got) = intake();
    let telemetry = Telemetry::start(config(&url, "environment-off"));
    assert_eq!(telemetry.state(), State::OffByEnvironment);
    let events = telemetry.events();
    drop(telemetry);
    for _ in 0..1025 {
        events.event("disabled", &[("key", "value")]);
    }
    assert!(got.lock().unwrap_or_else(PoisonError::into_inner).is_empty());
}

#[test]
fn enabled_without_a_token_does_nothing() {
    let telemetry = Telemetry::start(config("http://127.0.0.1:1", "token").client_token("").enabled(true));
    assert_eq!(telemetry.state(), State::NoToken);
    assert_eq!(telemetry.attach(gui::RunOptions::default()), gui::RunOptions::default());
}

/// The shared client token is built in: with no token from the app or the environment, an app still sends.
#[test]
fn the_shared_token_is_built_in() {
    let configured =
        std::env::var_os("GUI_TELEMETRY_CLIENT_TOKEN").is_some() || option_env!("GUI_TELEMETRY_CLIENT_TOKEN").is_some();
    if !configured {
        // Nothing listens there: the state is all this looks at.
        let config = Config::new(APP, folder("built-in"))
            .endpoint("http://127.0.0.1:1")
            .enabled(true);
        assert_eq!(Telemetry::start(config).state(), State::Active);
    }
    // No other key or token is written in its files: a Datadog key or client token is 32 hex digits, and an API or
    // application key must never be.
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut files = vec![root.join("README.md"), root.join("Cargo.toml")];
    let mut dirs: Vec<PathBuf> = ["src", "tests", "examples"].iter().map(|d| root.join(d)).collect();
    while let Some(dir) = dirs.pop() {
        for path in std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()) {
            if path.is_dir() {
                dirs.push(path);
            } else {
                files.push(path);
            }
        }
    }
    for file in files {
        let text = std::fs::read_to_string(&file)
            .unwrap()
            .replace(gui_telemetry::SHARED_CLIENT_TOKEN, "");
        let mut run = 0;
        for c in text.chars() {
            run = if c.is_ascii_hexdigit() { run + 1 } else { 0 };
            assert!(run < 32, "a key-like string in {}", file.display());
        }
    }
}

/// An app with its own logs token and no RUM application of its own files RUM under the shared one, with the shared
/// token: Datadog takes a RUM application's events only with that application's token.
#[test]
fn the_shared_rum_application_goes_with_the_shared_token() {
    let configured = std::env::var_os("GUI_TELEMETRY_RUM_APPLICATION").is_some()
        || option_env!("GUI_TELEMETRY_RUM_APPLICATION").is_some();
    if configured {
        return;
    }
    let (url, got) = intake();
    let config = Config::new(APP, folder("shared-rum"))
        .client_token("pubown")
        .endpoint(&url)
        .interval(Duration::from_millis(50))
        .enabled(true);
    let telemetry = Telemetry::start(config.clone());
    use_a_window(telemetry.attach(gui::RunOptions::default()));
    drop(telemetry);
    support::replay(config);
    let all = got.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let rum = all
        .lines()
        .filter(|l| l.starts_with("POST /api/v2/rum"))
        .collect::<Vec<_>>();
    let logs = all
        .lines()
        .filter(|l| l.starts_with("POST /api/v2/logs"))
        .collect::<Vec<_>>();
    assert!(!rum.is_empty() && !logs.is_empty(), "{all}");
    assert!(
        rum.iter().all(|l| l.contains(gui_telemetry::SHARED_CLIENT_TOKEN)),
        "{all}"
    );
    assert!(logs.iter().all(|l| l.contains("dd-api-key=pubown")), "{all}");
    assert!(all.contains(gui_telemetry::SHARED_RUM_APPLICATION), "{all}");
}

/// Without a RUM application the logs go out, and no RUM event nor any input does.
#[test]
fn without_a_rum_application_only_logs_are_sent() {
    let (url, got) = intake();
    let config = Config::new(APP, folder("no-rum"))
        .client_token("pubtest")
        .rum_application("")
        .endpoint(&url)
        .interval(Duration::from_millis(50))
        .enabled(true)
        .record_input(true);
    let telemetry = Telemetry::start(config.clone());
    assert_eq!(telemetry.state(), State::Active);
    let options = telemetry.attach(gui::RunOptions::default());
    assert!(options.on_input.is_none(), "input has nowhere to go");
    use_a_window(options);
    drop(telemetry);
    support::replay(config);
    let all = got.lock().unwrap_or_else(PoisonError::into_inner).clone();
    assert!(
        all.contains("POST /api/v2/logs") && all.contains("\"kind\":\"window\""),
        "{all}"
    );
    assert!(!all.contains("/api/v2/rum"), "{all}");
}

#[test]
fn a_window_sends_its_session_frames_events_and_an_earlier_crash() {
    let (url, got) = intake();
    let config = config(&url, "window").enabled(true);
    // A report a run that crashed would leave, as the recorder seals it.
    let crash = folder("window").join("gui-field-1-1-0.log");
    std::fs::write(
        &crash,
        "gui 0.2.1 -\n0.000000 incident abort 00ff frame 9 site session phase - location -\n",
    )
    .unwrap();
    let telemetry = Telemetry::start(config.clone());
    assert_eq!(telemetry.state(), State::Active);
    let options = telemetry.attach(gui::RunOptions::default());
    assert!(options.field.is_some() && options.profile.is_some());
    let window = gui::offscreen(
        || || gui::div().width(10.).height(10.).into_element(),
        options,
        (100, 100),
        1.,
        Duration::from_millis(16),
    )
    .unwrap();
    telemetry.events().event("opened", &[("page", "home")]);
    let wanted = [
        "dd-api-key=pubtest",
        "\"message\":\"session start\"",
        "\"incident.kind\":\"abort\"",
        "\"app.page\":\"home\"",
        "\"service\":\"my-app\"",
    ];
    let until = Instant::now().checked_add(Duration::from_secs(20)).unwrap();
    loop {
        let all = got.lock().unwrap_or_else(PoisonError::into_inner).clone();
        if wanted.iter().all(|needle| all.contains(needle)) {
            break;
        }
        assert!(Instant::now() < until, "got: {all}");
        std::thread::sleep(Duration::from_millis(20));
    }
    drop(window);
    drop(telemetry);
    support::replay(config);
    let all = got.lock().unwrap_or_else(PoisonError::into_inner).clone();
    // The window's frames went out as it closed: its profile and its records.
    assert!(
        all.contains("\"kind\":\"window\"") && all.contains("\"kind\":\"frames\""),
        "{all}"
    );
    // Once as a log and once as the RUM error.
    let aborts = all.matches("\"incident.kind\":\"abort\"").count();
    assert_eq!(aborts, 2, "sent once each: {all}");
}

#[test]
fn recorded_input_sends_clicks_and_typing_but_no_password() {
    use gui::window::Input;
    let (url, got) = intake();
    let config = config(&url, "record").enabled(true).record_input(true);
    let telemetry = Telemetry::start(config.clone());
    let options = telemetry.attach(gui::RunOptions::default());
    let session = telemetry.session().to_owned();
    assert!(options.on_input.is_some());
    let mut window = gui::offscreen(
        || {
            let name = gui::TextField::new("");
            let secret = gui::TextField::new("");
            move || {
                gui::profile::page("Settings");
                gui::div()
                    .width(300.)
                    .height(200.)
                    .child(
                        gui::div()
                            .named("Save")
                            .width(200.)
                            .height(40.)
                            .child(gui::text("Save changes")),
                    )
                    .child(gui::text_input(&name).width(200.).height(40.))
                    .child(
                        gui::text_input(&secret)
                            .input_type(gui::InputType::Password)
                            .width(200.)
                            .height(40.),
                    )
                    .into_element()
            }
        },
        options,
        (300, 200),
        1.,
        Duration::from_millis(16),
    )
    .unwrap();
    let pause = || std::thread::sleep(Duration::from_millis(150));
    let until = Instant::now().checked_add(Duration::from_secs(10)).unwrap();
    while window.presented().frame == 0 {
        assert!(Instant::now() < until);
        pause();
    }
    let click = |window: &mut gui::window::Offscreen, x: f32, y: f32| {
        window.input(Input::PointerMoved { x, y });
        window.input(Input::MouseDown { x, y });
        window.input(Input::MouseUp { x, y });
        pause();
    };
    let key = |window: &mut gui::window::Offscreen, c: &str| {
        window.input(Input::Key(gui::KeyEvent::for_test(
            gui::Key::Character(c.into()),
            Some(c.to_owned()),
            gui::Modifiers::default(),
        )));
        pause();
    };
    click(&mut window, 20., 10.);
    click(&mut window, 20., 60.);
    key(&mut window, "h");
    key(&mut window, "i");
    // Rest on the title long enough to hover it, then drag from it to the field below.
    window.input(Input::PointerMoved { x: 20., y: 10. });
    std::thread::sleep(Duration::from_millis(700));
    window.input(Input::MouseDown { x: 20., y: 10. });
    window.input(Input::PointerMoved { x: 150., y: 60. });
    window.input(Input::MouseUp { x: 150., y: 60. });
    pause();
    click(&mut window, 20., 100.);
    key(&mut window, "Z");
    key(&mut window, "Q");
    std::thread::sleep(Duration::from_millis(800));
    drop(window);
    drop(telemetry);
    support::replay(config);
    let all = got.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let rum: Vec<serde_json::Value> = all.lines().filter_map(|line| serde_json::from_str(line).ok()).collect();
    let view = rum
        .iter()
        .find(|e| e["type"] == "view" && e["view"]["name"] == "Settings")
        .unwrap();
    assert_eq!(view["view"]["url"], "app://my-app/Settings");
    assert_eq!(view["session"]["id"], session);
    let click = rum.iter().find(|e| e["action"]["target"]["name"] == "Save").unwrap();
    assert_eq!(click["context"]["input_kind"], "click");
    assert!(click["context"]["input_seq"].as_u64().unwrap() > 0);
    for needle in [
        "POST /api/v2/rum",
        "\"type\":\"view\"",
        "\"type\":\"click\"",
        "Save changes",
        "\"input_kind\":\"hover\"",
        "\"input_kind\":\"drag\"",
        "\"key\":\"h\"",
        "\"key\":\"i\"",
        "\"source\":\"flutter\"",
        // The password field's typing is there as bullets.
        "\"key\":\"•\"",
    ] {
        assert!(all.contains(needle), "missing {needle}");
    }
    // Inspect textual telemetry fields. A deflated frame encoded in base85 can
    // contain the two letters ZQ regardless of what the user typed.
    for mut body in all
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
    {
        if let Some(logs) = body.as_array_mut() {
            for log in logs.iter_mut().filter_map(serde_json::Value::as_object_mut) {
                log.remove("blob");
                log.remove("profile");
            }
        }
        for secret in ["\"Z\"", "\"Q\"", "ZQ", "type \\\"Z"] {
            assert!(
                !body.to_string().contains(secret),
                "a plaintext telemetry field contained the password"
            );
        }
    }
}

#[test]
fn field_send_b_revisit_and_exact_input_membership() {
    use gui::window::Input;
    let (url, got) = intake();
    let config = config(&url, "visits").enabled(true).interval(Duration::from_secs(2));
    let telemetry = Telemetry::start(config.clone());
    let options = telemetry.attach(gui::RunOptions::default());
    let mut window = gui::offscreen(
        || {
            || {
                gui::once::component(|| {
                    let settings = gui::Signal::new(false);
                    let page = move || if settings.get() { "Settings" } else { "Home" };
                    gui::Effect::new(move || gui::profile::page(page()));
                    gui::div()
                        .named("navigation")
                        .width(100.)
                        .height(100.)
                        .on_click(move |_| settings.update(|value| *value = !*value))
                        .child(gui::text_bound(move || page().to_owned()))
                })
                .into_element()
            }
        },
        options,
        (100, 100),
        1.,
        Duration::from_millis(16),
    )
    .unwrap();
    let until = Instant::now().checked_add(Duration::from_secs(10)).unwrap();
    while window.presented().frame == 0 {
        assert!(Instant::now() < until, "window never drew");
        std::thread::sleep(Duration::from_millis(10));
    }
    for _ in 0..2 {
        let before = window.presented().frame;
        window.input(Input::MouseDown { x: 20., y: 20. });
        window.input(Input::MouseUp { x: 20., y: 20. });
        let until = Instant::now().checked_add(Duration::from_secs(5)).unwrap();
        while window.presented().frame == before {
            assert!(Instant::now() < until, "navigation never presented");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    drop(window);
    drop(telemetry);
    support::replay(config);
    let all = got.lock().unwrap_or_else(PoisonError::into_inner);
    let events: Vec<serde_json::Value> = all.lines().filter_map(|line| serde_json::from_str(line).ok()).collect();
    let mut visits = std::collections::BTreeMap::new();
    let mut starts = std::collections::BTreeMap::new();
    let mut clicks = Vec::new();
    for event in events {
        if event["type"] == "view" {
            starts.insert(
                event["view"]["id"].as_str().unwrap().to_owned(),
                event["date"].as_u64().unwrap(),
            );
            visits.insert(
                event["view"]["id"].as_str().unwrap().to_owned(),
                event["view"]["name"].as_str().unwrap().to_owned(),
            );
        } else if event["action"]["type"] == "click" {
            clicks.push(event);
        }
    }
    let home = visits.values().filter(|name| name.as_str() == "Home").count();
    let settings = visits.values().filter(|name| name.as_str() == "Settings").count();
    assert_eq!((home, settings), (2, 1));
    assert_eq!(clicks.len(), 2);
    let logged: Vec<serde_json::Value> = all
        .lines()
        .filter_map(|line| serde_json::from_str::<Vec<_>>(line).ok())
        .flatten()
        .collect();
    let mut members = std::collections::BTreeMap::new();
    let mut frames = std::collections::BTreeMap::new();
    let blobs: Vec<_> = logged
        .iter()
        .filter(|log| log["kind"] == "frames")
        .filter_map(|log| log["blob"].as_str())
        .collect();
    let decoded = frame_wire::decode_blobs(&blobs).unwrap();
    for blob in decoded.as_array().unwrap() {
        read_present_members(blob, &mut members, &mut frames);
    }
    let mut visits: Vec<_> = visits.into_iter().collect();
    visits.sort_by_key(|(id, _)| starts.get(id).copied());
    for (click, (visit_id, _)) in clicks.iter().zip(&visits) {
        assert_eq!(click["view"]["id"], visit_id.as_str());
        assert_eq!(click["action"]["target"]["name"], "navigation");
        let ctx = &click["context"];
        let window = u16::try_from(ctx["window"].as_u64().unwrap()).unwrap();
        let seq = u32::try_from(ctx["input_seq"].as_u64().unwrap()).unwrap();
        let &(present, arrival, shown) = members.get(&(window, seq)).unwrap();
        assert_eq!(ctx["present_seq"], present);
        assert_eq!(ctx["mono_ns"], arrival);
        assert_eq!(ctx["shown_ns"], shown);
        let frame = ctx["frame"].as_u64().unwrap();
        let &(t0, shown_delta) = frames.get(&(window, frame)).unwrap();
        assert_eq!(t0.saturating_add(u64::from(shown_delta)), shown);
    }
}

#[test]
fn every_observed_page_visit_gets_a_view_or_a_drop_count() {
    const VISITS: u64 = 1500;
    let (url, got) = intake();
    let config = config(&url, "view-pressure")
        .enabled(true)
        .interval(Duration::from_secs(3600));
    let telemetry = Telemetry::start(config.clone());
    let options = telemetry.attach(gui::RunOptions::default());
    let mut scene = gui::Scenario::measuring(|| gui::text("page"), 100, 100, 1.).unwrap();
    scene.act("attach", || options.profile.unwrap().attach());
    for index in 0..VISITS {
        scene.act("visit", || {
            gui::profile::page(if index % 2 == 0 { "Home" } else { "Settings" })
        });
        scene.settle().unwrap();
        if index % 16 == 0 {
            telemetry.events().event("worker-wake", &[]);
        }
    }
    drop(scene);
    drop(telemetry);
    support::replay(config);
    let all = got.lock().unwrap_or_else(PoisonError::into_inner);
    let mut visits = std::collections::BTreeSet::new();
    let mut dropped = 0u64;
    let mut frames_dropped = 0u64;
    for line in all.lines() {
        if let Ok(event) = serde_json::from_str::<serde_json::Value>(line) {
            if event.get("type").is_some_and(|kind| kind == "view") {
                // A visit open when a window closed has two snapshots.
                visits.insert(event["view"]["id"].as_str().unwrap().to_owned());
            }
            if let Some(logs) = event.as_array() {
                let sum = |key: &str| logs.iter().filter_map(|log| log.get(key)?.as_u64()).sum::<u64>();
                dropped = dropped.saturating_add(sum("dropped.rum"));
                frames_dropped = frames_dropped.saturating_add(sum("frames_dropped"));
            }
        }
    }
    // A visit reaches RUM in its frames, so the count holds only when the pool dropped none.
    assert_eq!(frames_dropped, 0);
    assert_eq!(u64::try_from(visits.len()).unwrap() + dropped, VISITS);
}

/// Join the v3 referee's independently decoded fields to RUM.
type PresentMembers = std::collections::BTreeMap<(u16, u32), (u32, u64, u64)>;
type JoinedFrames = std::collections::BTreeMap<(u16, u64), (u64, u32)>;

fn read_present_members(blob: &serde_json::Value, members: &mut PresentMembers, frames: &mut JoinedFrames) {
    use frame_wire::read_hex;

    for record in blob[0].as_array().unwrap() {
        let frame = record.as_str().unwrap();
        let window = u16::from_le_bytes(read_hex(frame, 2));
        let sequence = u64::from_le_bytes(read_hex(frame, 8));
        let t0 = u64::from_le_bytes(read_hex(frame, 24));
        let shown_delta = u32::from_le_bytes(read_hex(frame, 80));
        frames.insert((window, sequence), (t0, shown_delta));
    }
    let window = u16::try_from(blob[2].as_u64().unwrap()).unwrap();
    for row in blob[1].as_array().unwrap() {
        let record = row[0].as_str().unwrap();
        assert_eq!(read_hex::<1>(record, 0), [2]);
        let shown = u64::from_le_bytes(read_hex(record, 48));
        let present = u32::from_le_bytes(read_hex(record, 56));
        for member in row[1].as_array().unwrap() {
            let seq = u32::try_from(member[0].as_u64().unwrap()).unwrap();
            let at = member[1].as_u64().unwrap();
            assert!(members.insert((window, seq), (present, at, shown)).is_none());
        }
    }
}

#[test]
fn field_send_b_scrolls_are_one_action_per_gesture() {
    let (url, got) = intake();
    let config = config(&url, "scroll").enabled(true);
    let telemetry = Telemetry::start(config.clone());
    let (sent, observer) = std::sync::mpsc::channel();
    let options = telemetry.attach(
        gui::RunOptions::default().on_input(Some(gui::observe::InputObserver::new(move |event| {
            if let Some(gesture) = event.gesture {
                assert!(sent.send(gesture).is_ok());
            }
        }))),
    );
    let mut window = gui::offscreen(
        || {
            || {
                gui::once::component(|| {
                    gui::div()
                        .width(100.)
                        .height(100.)
                        .overflow_y(gui::Overflow::Scroll)
                        .child(gui::div().height(2000.).child(gui::text("Scroll")))
                })
                .named("Results")
                .into_element()
            }
        },
        options,
        (100, 100),
        1.,
        Duration::from_millis(16),
    )
    .unwrap();
    let until = Instant::now().checked_add(Duration::from_secs(5)).unwrap();
    while window.presented().frame == 0 {
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(10));
    }
    window.input(gui::window::Input::PointerMoved { x: 20., y: 20. });
    let mut gestures = Vec::new();
    for _ in 0..2 {
        for _ in 0..3 {
            window.wheel((0., 15.), true);
        }
        gestures.push(observer.recv_timeout(Duration::from_secs(5)).unwrap());
    }
    drop(window);
    drop(telemetry);
    support::replay(config);
    let all = got.lock().unwrap_or_else(PoisonError::into_inner);
    let scrolls: Vec<_> = all
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter(|event| event["action"]["type"] == "scroll")
        .collect();
    assert_eq!(scrolls.len(), 2);
    for (event, gesture) in scrolls.iter().zip(gestures) {
        assert_eq!(
            event["context"]["components"].as_array().unwrap().last().unwrap(),
            "Results"
        );
        assert!(event["action"]["target"]["name"].as_str().unwrap().ends_with("Results"));
        let ctx = &event["context"];
        assert_eq!(ctx["input_seq"], gesture.first_input_seq);
        assert_eq!(ctx["frames"], gesture.frames);
        assert_eq!(ctx["missed"], gesture.missed);
        assert_eq!(ctx["distance_px"], gesture.distance);
        let expected = Duration::from_micros(gesture.latency_p95_us).as_secs_f64() * 1_000.0;
        assert!((ctx["latency_ms"].as_f64().unwrap() - expected).abs() < 0.000_001);
    }
}

#[test]
fn retired_scroller_keeps_its_gesture_target() {
    let (url, got) = intake();
    let config = config(&url, "retired-scroller").enabled(true);
    let carry = config.directory().join("spool/carry");
    let telemetry = Telemetry::start(config.clone());
    let (control, receiver) = std::sync::mpsc::channel();
    let (completed, seen) = std::sync::mpsc::channel();
    let options = telemetry.attach(
        gui::RunOptions::default().on_input(Some(gui::observe::InputObserver::new(move |input| {
            if input.gesture.is_some() {
                completed.send(input).unwrap();
            }
        }))),
    );
    let observer = options.on_input.clone().unwrap();
    let mut window = gui::offscreen(
        move || {
            move || {
                gui::once::component(move || {
                    let visible = gui::Signal::new(true);
                    control.send(gui::mailbox(move |()| visible.set(false))).unwrap();
                    gui::div().size(100.).child(gui::component::show(
                        move || visible.get(),
                        || {
                            gui::once::component(|| {
                                gui::div()
                                    .width(100.)
                                    .height(100.)
                                    .overflow_y(gui::Overflow::Scroll)
                                    .child(gui::div().height(2000.).child(gui::text("rows")))
                            })
                            .named("ResultsList")
                        },
                    ))
                })
                .into_element()
            }
        },
        options,
        (100, 100),
        1.,
        Duration::from_millis(16),
    )
    .unwrap();
    let remove = receiver.recv_timeout(Duration::from_secs(5)).unwrap();
    let until = Instant::now() + Duration::from_secs(5);
    while window.presented().scrollers.is_empty() {
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(5));
    }
    window.input(gui::window::Input::PointerMoved { x: 20., y: 20. });
    let before = window.presented().frame;
    window.wheel((0., 15.), true);
    while window.presented().frame == before {
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(5));
    }
    remove.send(()).unwrap();
    while !window.presented().scrollers.is_empty() {
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(5));
    }
    let mut unknown = seen.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(unknown.path.is_empty(), "slot was still live");
    // A known site whose name table is unavailable is distinct from an unknown target.
    let mut unnamed = unknown.clone();
    unnamed.gesture.as_mut().unwrap().scroller_site = u32::MAX;
    assert!(observer.tell(unnamed));
    let gesture = unknown.gesture.as_mut().unwrap();
    assert_ne!(gesture.scroller_site, 0);
    gesture.scroller_site = 0;
    assert!(observer.tell(unknown));
    drop(window);
    drop(telemetry);
    support::replay(config);
    let all = got.lock().unwrap_or_else(PoisonError::into_inner);
    let actions: Vec<_> = all
        .lines()
        .filter_map(|s| serde_json::from_str::<serde_json::Value>(s).ok())
        .filter(|e| e["action"]["type"] == "scroll")
        .collect();
    assert_eq!(actions.len(), 3);
    let action = &actions[0];
    assert!(
        action["action"]["target"]["name"]
            .as_str()
            .unwrap()
            .ends_with("ResultsList")
    );
    assert_eq!(actions[1]["action"]["target"]["name"], "");
    assert_eq!(actions[2]["action"]["target"]["name"], "");
    let reported: u64 = all
        .lines()
        .filter_map(|s| serde_json::from_str::<Vec<serde_json::Value>>(s).ok())
        .flatten()
        .filter_map(|log| log["dropped.scroll_targets"].as_u64())
        .sum();
    let carried = std::fs::read_to_string(carry).unwrap_or_default();
    let pending: u64 = carried
        .lines()
        .filter_map(|line| line.strip_prefix("scroll_targets "))
        .map(|n| n.parse::<u64>().unwrap())
        .sum();
    assert_eq!(reported + pending, 1);
}
