//! On macOS, run `cargo run -p shadcn --example live_close_check`.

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

    #[expect(
        clippy::disallowed_types,
        reason = "the native check observes the window process exiting"
    )]
    pub fn run() -> Check<()> {
        let executable = std::env::current_exe()?;
        if std::env::args_os().any(|a| a == "--resize-check") {
            return worker();
        }
        let dir = executable
            .parent()
            .ok_or("missing build directory")?
            .join(format!("live-close-{}", std::process::id()));
        fs::create_dir(&dir)?;
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        let port = listener.local_addr()?.port();
        let (post, held) = mpsc::channel();
        thread::spawn(move || {
            drop(post.send(hold_post(listener)));
        });
        let mut child = Command::new(executable)
            .arg("--resize-check")
            .env("FIELD_CLOSE_CHECK_DIR", &dir)
            .env("FIELD_CLOSE_CHECK_PORT", port.to_string())
            .env_remove("GUI_REPLAY")
            .env_remove("GUI_FIELD")
            .env_remove("GUI_TELEMETRY")
            .env("GUI_DECORATIONS", "server")
            .stdin(Stdio::piped())
            .spawn()?;
        let result = check(&mut child, &dir, held);
        if result.is_err() {
            drop(child.kill());
            drop(child.wait());
            eprintln!("Field folder: {}", dir.display());
        } else {
            fs::remove_dir_all(dir)?;
        }
        result
    }

    // Return the open socket after receiving the complete POST. It stays open
    // without an acknowledgement until the parent has checked the child's exit.
    fn hold_post(listener: TcpListener) -> std::io::Result<TcpStream> {
        let (socket, _) = listener.accept()?;
        socket.set_read_timeout(Some(STARTUP))?;
        let mut input = BufReader::new(socket);
        let mut line = String::new();
        input.read_line(&mut line)?;
        if !line.starts_with("POST /api/v2/logs?") {
            return Err(std::io::Error::other("expected a logs POST"));
        }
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
        if bytes == 0 || std::io::copy(&mut (&mut input).take(bytes), &mut std::io::sink())? != bytes {
            return Err(std::io::Error::other("incomplete POST"));
        }
        Ok(input.into_inner())
    }

    fn check(child: &mut Child, dir: &Path, held: mpsc::Receiver<std::io::Result<TcpStream>>) -> Check<()> {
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
            .write_all(b"close\n")?;
        let status = loop {
            if let Some(status) = child.try_wait()? {
                break status;
            }
            if start.elapsed() >= CLOSE {
                return Err("native close exceeded 300 ms with its POST held".into());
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
        println!("PASS native close to exit 0 in {elapsed:.1?} (300 ms bound, POST unacknowledged)");
        println!(
            "PASS closing window and {recorded} frame records, final inactive view and CloseProbe click in the same session"
        );
        Ok(())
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
        let config = shadcn::telemetry::Config::new(gui::field::app!(), &dir)
            .endpoint(format!("http://127.0.0.1:{port}/api/v2"))
            .client_token("local-test")
            .rum_application("live-close-check");
        let window = gui_display::use_mouse_resize_check();
        let (frames, drawn) = mpsc::channel();
        let clicked = Arc::new(AtomicBool::new(false));
        let observed = Arc::clone(&clicked);
        let options = gui::RunOptions::default().on_frame(Some(gui::FrameObserver::new(move |_| {
            frames.send(observed.load(Ordering::Acquire)).ok();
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
                if command.trim() != "close" {
                    return Err("missing close command".into());
                }
                click(&window, left + 14.0, top + 14.0)
            };
            if let Err(error) = drive() {
                eprintln!("native driver: {error}");
            }
        });
        shadcn::run_with(
            "Live close check",
            move |_events| {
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
            },
            options,
            config,
        )
    }
}
