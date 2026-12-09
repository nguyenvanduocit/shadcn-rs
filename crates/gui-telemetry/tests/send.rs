//! What reaches the intake, from a real (offscreen) window to a local HTTP server.

#![expect(clippy::unwrap_used, reason = "a failed step is a failed test")]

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
    telemetry.event("opened", &[("page", "home")]);
    use_a_window(options);
    drop(telemetry);
    std::thread::sleep(Duration::from_millis(200));
    let all = got.lock().unwrap_or_else(PoisonError::into_inner).clone();
    assert!(all.is_empty(), "sent while off: {all}");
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
    let telemetry = Telemetry::start(config);
    use_a_window(telemetry.attach(gui::RunOptions::default()));
    drop(telemetry);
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
    let telemetry = Telemetry::start(config);
    assert_eq!(telemetry.state(), State::Active);
    let options = telemetry.attach(gui::RunOptions::default());
    assert!(options.on_input.is_none(), "input has nowhere to go");
    use_a_window(options);
    drop(telemetry);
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
    let telemetry = Telemetry::start(config);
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
    telemetry.event("opened", &[("page", "home")]);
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
    let telemetry = Telemetry::start(config(&url, "record").enabled(true).record_input(true));
    let options = telemetry.attach(gui::RunOptions::default());
    assert!(options.on_input.is_some());
    let mut window = gui::offscreen(
        || {
            let name = gui::TextField::new("");
            let secret = gui::TextField::new("");
            move || {
                gui::div()
                    .width(300.)
                    .height(200.)
                    .child(gui::div().width(200.).height(40.).child(gui::text("Save changes")))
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
    let all = got.lock().unwrap_or_else(PoisonError::into_inner).clone();
    for needle in [
        "POST /api/v2/rum",
        "\"type\":\"view\"",
        "\"type\":\"click\"",
        "Save changes",
        "hover \\\"Save changes\\\"",
        "drag \\\"Save changes\\\" → ",
        "\"text\":\"hi\"",
        "\"source\":\"flutter\"",
        // The password field's typing is there as bullets.
        "\"name\":\"type \\\"••\\\"\"",
    ] {
        assert!(all.contains(needle), "missing {needle}: {all}");
    }
    for secret in ["\"Z\"", "\"Q\"", "ZQ", "type \\\"Z"] {
        assert!(!all.contains(secret), "the password left ({secret}): {all}");
    }
}
