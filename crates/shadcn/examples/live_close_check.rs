//! On macOS, run `cargo run -p shadcn --example live_close_check`.
//!
//! An app window ends five ways (`WAYS`). Each time what the run recorded must be in the spool when the process
//! has ended, with the intake never answering; the next run must deliver it; and the app's exit observer must have been
//! told once where the process ended without giving control back, else not at all.

#[cfg(not(target_os = "macos"))]
fn main() -> std::process::ExitCode {
    eprintln!("FAIL the native window-close check requires macOS");
    std::process::ExitCode::FAILURE
}

#[cfg(target_os = "macos")]
fn main() -> std::process::ExitCode {
    match mac::run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("FAIL {error}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(target_os = "macos")]
#[expect(
    clippy::disallowed_methods,
    reason = "the live OS check drives a child process, its loopback intake and its spool"
)]
mod mac {
    use std::error::Error;
    use std::fs;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::path::{Path, PathBuf};
    use std::process::{Child, Command, Stdio};
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    };
    use std::thread;
    use std::time::{Duration, Instant};

    use gui::prelude::*;
    use gui_display::{ResizePointer, ResizeWindow};
    use serde_json::Value;

    type Check<T> = Result<T, Box<dyn Error>>;
    const STARTUP: Duration = Duration::from_secs(15);
    const CLOSE: Duration = Duration::from_millis(300);
    /// How the run ends, and whether the exit observer is told.
    const WAYS: [(&str, bool); 5] = [
        // The close button, under `shadcn::run_with`: it returns from `gui::run_until_closed` and drops telemetry.
        ("close", false),
        // The same under `gui::run_until_closed` itself, the app queueing an event after it returns.
        ("close-returning", false),
        // The same under `gui::run`, which ends the process itself.
        ("close-gui-run", true),
        ("command-q", true),
        ("menu-quit", true),
    ];
    /// The event `close-returning` queues after its window.
    const AFTER: &str = "after the window";
    const TITLE: &str = "Live close check";

    pub fn run() -> Check<()> {
        if std::env::args_os().any(|a| a == "--resize-check") {
            return worker();
        }
        let mut failed = Vec::new();
        for (way, told) in WAYS {
            if let Err(error) = run_way(way, told) {
                eprintln!("FAIL {way}: {error}");
                failed.push(way);
            }
        }
        if failed.is_empty() {
            Ok(())
        } else {
            Err(format!("ended by {}", failed.join(", ")).into())
        }
    }

    #[expect(
        clippy::disallowed_types,
        reason = "the native check observes the window process exiting"
    )]
    fn start(dir: &Path, port: u16, way: &str) -> Check<Child> {
        Ok(Command::new(std::env::current_exe()?)
            .arg("--resize-check")
            .env("FIELD_CLOSE_CHECK_DIR", dir)
            .env("FIELD_CLOSE_CHECK_PORT", port.to_string())
            .env("FIELD_CLOSE_CHECK_WAY", way)
            .env_remove("GUI_REPLAY")
            .env_remove("GUI_FIELD")
            .env_remove("GUI_TELEMETRY")
            .env("GUI_DECORATIONS", "server")
            .stdin(Stdio::piped())
            .spawn()?)
    }

    fn run_way(way: &str, told: bool) -> Check<()> {
        let dir = std::env::current_exe()?
            .parent()
            .ok_or("missing build directory")?
            .join(format!("live-close-{}-{way}", std::process::id()));
        fs::create_dir(&dir)?;
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        let port = listener.local_addr()?.port();
        let (post, held) = mpsc::channel();
        thread::spawn(move || {
            drop(post.send(hold_post(listener)));
        });
        let mut child = start(&dir, port, way)?;
        let saved = check(&mut child, &dir, held, way, told);
        if saved.is_err() {
            drop(child.kill());
            drop(child.wait());
        }
        let result = saved.and_then(|session| next_run_delivers(&dir, &session, way));
        if result.is_err() {
            eprintln!("Field folder: {}", dir.display());
        } else {
            fs::remove_dir_all(dir)?;
        }
        result
    }

    /// Start the app again on the same folder, its intake answering: the window log `session` left must arrive.
    fn next_run_delivers(dir: &Path, session: &str, way: &str) -> Check<()> {
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        let port = listener.local_addr()?.port();
        let (post, posts) = mpsc::channel();
        thread::spawn(move || {
            for socket in listener.incoming().flatten() {
                let Ok((line, body, mut socket)) = read_post(socket) else {
                    continue;
                };
                let answer = b"HTTP/1.1 202 Accepted\r\ncontent-length: 0\r\nconnection: close\r\n\r\n";
                if socket.write_all(answer).is_err() || post.send((line, body)).is_err() {
                    return;
                }
            }
        });
        let mut child = start(dir, port, way)?;
        let until = Instant::now().checked_add(STARTUP).ok_or("no deadline")?;
        let arrived = loop {
            let Ok((line, body)) = posts.recv_timeout(until.saturating_duration_since(Instant::now())) else {
                break false;
            };
            if !line.starts_with("POST /api/v2/logs?") {
                continue;
            }
            let body = miniz_oxide::inflate::decompress_to_vec_zlib(&body).unwrap_or(body);
            let logs: Vec<Value> = serde_json::from_slice(&body)?;
            if logs
                .iter()
                .any(|log| log["kind"] == "window" && log["session_id"] == session)
            {
                break true;
            }
        };
        drop(child.kill());
        drop(child.wait());
        if !arrived {
            return Err("the next run did not deliver the window log".into());
        }
        println!("PASS {way}: the next run delivered the closing window's log");
        Ok(())
    }

    // Return the open socket after receiving the complete POST. It stays open
    // without an acknowledgement until the parent has checked the child's exit.
    fn hold_post(listener: TcpListener) -> std::io::Result<TcpStream> {
        let (line, _, socket) = read_post(listener.accept()?.0)?;
        if !line.starts_with("POST /api/v2/logs?") {
            return Err(std::io::Error::other("expected a logs POST"));
        }
        Ok(socket)
    }

    /// The request line and body of the POST `socket` brings, and the socket to answer on.
    fn read_post(socket: TcpStream) -> std::io::Result<(String, Vec<u8>, TcpStream)> {
        socket.set_read_timeout(Some(STARTUP))?;
        let mut input = BufReader::new(socket);
        let (mut request, mut line) = (String::new(), String::new());
        input.read_line(&mut request)?;
        let mut bytes = 0;
        loop {
            line.clear();
            if input.read_line(&mut line)? == 0 || line == "\r\n" {
                break;
            }
            if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                bytes = value.trim().parse().map_err(std::io::Error::other)?;
            }
        }
        let mut body = Vec::new();
        (&mut input).take(bytes).read_to_end(&mut body)?;
        if body.is_empty() || u64::try_from(body.len()).ok() != Some(bytes) {
            return Err(std::io::Error::other("incomplete POST"));
        }
        Ok((request, body, input.into_inner()))
    }

    /// End the run by `way` and check what it left in the spool: its session.
    fn check(
        child: &mut Child,
        dir: &Path,
        held: mpsc::Receiver<std::io::Result<TcpStream>>,
        way: &str,
        told: bool,
    ) -> Check<String> {
        let startup = Instant::now();
        let _socket = held.recv_timeout(STARTUP)??;
        while !dir.join("ready").exists() {
            if let Some(status) = child.try_wait()? {
                return Err(format!("worker exited early: {status}").into());
            }
            if startup.elapsed() >= STARTUP {
                return Err("timed out waiting for click and repaint".into());
            }
            thread::sleep(Duration::from_millis(2));
        }
        let start = Instant::now();
        child
            .stdin
            .take()
            .ok_or("missing command pipe")?
            .write_all(format!("{way}\n").as_bytes())?;
        let status = loop {
            if let Some(status) = child.try_wait()? {
                break status;
            }
            if start.elapsed() >= CLOSE {
                return Err("the process did not end within 300 ms with its POST held".into());
            }
            thread::sleep(Duration::from_millis(1));
        };
        let elapsed = start.elapsed();
        if !status.success() || elapsed > CLOSE {
            return Err(format!("exit {status} after {elapsed:?}").into());
        }
        let mut records = Vec::new();
        for item in fs::read_dir(dir.join("spool"))? {
            let path = item?.path();
            if path.extension().is_some_and(|ext| ext == "jsonl") {
                for line in fs::read_to_string(path)?.lines() {
                    records.push(serde_json::from_str::<Value>(line)?);
                }
            }
        }
        let session = records
            .iter()
            .find(|r| r["kind"] == "session")
            .and_then(|r| r["session_id"].as_str())
            .ok_or("missing session")?;
        let window = records
            .iter()
            .find(|r| {
                r["kind"] == "window"
                    && r["session_id"] == session
                    && r["dur_ns"].as_u64().is_some_and(|n| (1..10_000_000_000).contains(&n))
            })
            .ok_or("missing partial window at close")?;
        let frames = window["frames"].as_u64().ok_or("missing window frame count")?;
        let recorded: u64 = records
            .iter()
            .filter(|r| {
                r["kind"] == "frames" && r["session_id"] == session && r["window_index"] == window["window_index"]
            })
            .filter_map(|r| r["frames"].as_u64())
            .sum();
        if frames < 2 || recorded != frames {
            return Err(format!("closing window: {frames} frames, {recorded} in frames logs").into());
        }
        let rum = || {
            records
                .iter()
                .filter(|r| r.pointer("/session/id").and_then(Value::as_str) == Some(session))
        };
        if !rum().any(|r| r["type"] == "view" && r.pointer("/view/is_active").and_then(Value::as_bool) == Some(false)) {
            return Err("missing final inactive view".into());
        }
        if !rum().any(|r| {
            r.pointer("/action/type").and_then(Value::as_str) == Some("click")
                && r.pointer("/action/target/name")
                    .and_then(Value::as_str)
                    .is_some_and(|name| name.ends_with("CloseProbe"))
        }) {
            return Err("missing RUM action for native content click".into());
        }
        let tells = fs::read(dir.join("told")).map_or(0, |bytes| bytes.len());
        if tells != usize::from(told) {
            return Err(format!("the exit observer was told {tells} times").into());
        }
        if way == "close-returning" && !records.iter().any(|r| r["kind"] == "event" && r["message"] == AFTER) {
            return Err("missing the event queued after the window".into());
        }
        println!("PASS {way}: to exit 0 in {elapsed:.1?} (300 ms bound, POST unacknowledged)");
        println!(
            "PASS {way}: closing window and {recorded} frame records, final inactive view and CloseProbe click in the same session"
        );
        Ok(session.to_owned())
    }

    fn click(window: &ResizeWindow, x: f64, y: f64) -> Check<()> {
        if window.post(ResizePointer::Down, x, y) && window.post(ResizePointer::Up, x, y) {
            Ok(())
        } else {
            Err("could not post AppKit click".into())
        }
    }

    fn worker() -> Check<()> {
        let dir = PathBuf::from(std::env::var_os("FIELD_CLOSE_CHECK_DIR").ok_or("missing field folder")?);
        let port = std::env::var("FIELD_CLOSE_CHECK_PORT")?.parse::<u16>()?;
        let way = std::env::var("FIELD_CLOSE_CHECK_WAY")?;
        let config = shadcn::telemetry::Config::new(gui::field::app!(), &dir)
            .endpoint(format!("http://127.0.0.1:{port}/api/v2"))
            .client_token("local-test")
            .rum_application("live-close-check");
        let window = gui_display::use_mouse_resize_check();
        let (frames, drawn) = mpsc::channel();
        let clicked = Arc::new(AtomicBool::new(false));
        let observed = Arc::clone(&clicked);
        let told = dir.join("told");
        let options = gui::RunOptions::default()
            .on_frame(Some(gui::FrameObserver::new(move |_| {
                frames.send(observed.load(Ordering::Acquire)).ok();
            })))
            // Set before telemetry's, which calls it. One byte a call.
            .on_exit(Some(gui::ExitObserver::new(move || {
                let mut tells = fs::read(&told).unwrap_or_default();
                tells.push(b'1');
                if let Err(error) = fs::write(&told, tells) {
                    eprintln!("exit observer: {error}");
                }
            })));
        thread::spawn(move || {
            let drive = || -> Check<()> {
                let window = window.recv_timeout(STARTUP)?.ok_or("missing AppKit window")?;
                drawn.recv_timeout(STARTUP)?;
                let [left, top, width, height] = window.frame();
                click(&window, left + width * 0.5, top + height * 0.5)?;
                while !drawn.recv_timeout(STARTUP)? {}
                fs::write(dir.join("ready"), b"clicked and redrawn")?;
                let mut command = String::new();
                std::io::stdin().read_line(&mut command)?;
                match command.trim() {
                    "close" | "close-returning" | "close-gui-run" => click(&window, left + 14.0, top + 14.0),
                    "command-q" if window.command_q() => Ok(()),
                    "menu-quit" => {
                        window.choose_quit();
                        Ok(())
                    }
                    other => Err(format!("cannot end by {other:?}").into()),
                }
            };
            if let Err(error) = drive() {
                eprintln!("native driver: {error}");
            }
        });
        if way != "close-returning" && way != "close-gui-run" {
            shadcn::run_with(TITLE, move |_events| probe(clicked), options, config);
        }
        let telemetry = shadcn::telemetry::Telemetry::start(config);
        let options = telemetry.attach(options);
        if way == "close-gui-run" {
            gui::run(TITLE, move || probe(clicked), options);
        }
        let result = gui::run_until_closed(TITLE, move || probe(clicked), options);
        telemetry.events().event(AFTER, &[]);
        drop(telemetry);
        result.map_err(Into::into)
    }

    /// Fills the window and changes on a click.
    fn probe(clicked: Arc<AtomicBool>) -> impl FnOnce() -> gui::Element + Clone + 'static {
        move || {
            let changed = gui::Signal::new(false);
            gui::div()
                .named("CloseProbe")
                .size(pct(100.0))
                .background(move || {
                    if changed.get() {
                        gui::Color::WHITE
                    } else {
                        gui::Color::BLACK
                    }
                })
                .on_click(move |_| {
                    clicked.store(true, Ordering::Release);
                    changed.set(true);
                })
                .into_element()
        }
    }
}
