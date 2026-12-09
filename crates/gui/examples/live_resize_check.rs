//! `cargo run -p gui --features testing --example live_resize_check -- --resize-check`
//! posts native mouse drags to the test process on macOS.
//! Set `GUI_LIVE_RESIZE_SLOW_MS` to delay painting at each new size.

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("The native drag check requires macOS");
}

#[cfg(target_os = "macos")]
fn main() -> Result<(), String> {
    mac::run()
}

#[cfg(target_os = "macos")]
mod mac {
    use std::io::Read;
    use std::path::PathBuf;
    use std::process::{Command, Stdio};
    use std::sync::mpsc;
    use std::time::Duration;

    use gui::prelude::*;
    use gui_display::{ResizePointer, ResizeWindow};

    const EDGES: [&str; 4] = ["right", "bottom", "left", "top"];

    pub fn run() -> Result<(), String> {
        let mut args = std::env::args_os();
        if !args.any(|arg| arg == "--resize-check") {
            return gui::app::run_until_closed(
                "Live resize check",
                || || panel(gui::Signal::new(false), Duration::ZERO),
                gui::app::RunOptions::default(),
            );
        }
        if std::env::args_os().any(|arg| arg == "--native-resize-worker") {
            worker()
        } else {
            check()
        }
    }

    fn panel(changed: gui::Signal<bool>, slow: Duration) -> gui::Element {
        gui::div()
            .size(pct(100.0))
            .background(move || {
                let _size = gui::environment::window_size();
                if !slow.is_zero() {
                    std::thread::sleep(slow);
                }
                gui::Color::hex(if changed.get() { 0x236443 } else { 0x293751 })
            })
            .child(
                gui::div()
                    .width(pct(100.0))
                    .height(28.0)
                    .background(gui::Color::hex(0xf1d08e)),
            )
            .into_element()
    }

    fn worker() -> Result<(), String> {
        let frame = gui_display::use_mouse_resize_check();
        let (repaint, after_drag) = mpsc::channel::<gui::Sender<()>>();
        let slow = std::env::var("GUI_LIVE_RESIZE_SLOW_MS")
            .ok()
            .and_then(|value| value.parse().ok())
            .map_or(Duration::ZERO, Duration::from_millis);
        std::thread::Builder::new()
            .name("native mouse drags".to_owned())
            .spawn(move || {
                let Some(window) = frame.recv_timeout(Duration::from_secs(10)).ok().flatten() else {
                    eprintln!("drag driver error: AppKit window unavailable");
                    return;
                };
                let result = drag_edges(&window).and_then(|()| check_repaint(&after_drag));
                if let Err(error) = result {
                    eprintln!("drag driver error: {error}");
                }
                window.finish();
            })
            .map_err(|error| error.to_string())?;
        gui::app::run_until_closed(
            "Live resize check",
            move || {
                let changed = gui::Signal::new(false);
                repaint.send(gui::mailbox(move |()| changed.set(true))).ok();
                move || panel(changed, slow)
            },
            gui::app::RunOptions::default(),
        )
    }

    fn check_repaint(after_drag: &mpsc::Receiver<gui::Sender<()>>) -> Result<(), &'static str> {
        let trace = std::env::var_os("GUI_RECORD_INPUT").ok_or("post-drag trace unavailable")?;
        let repaint = after_drag
            .recv_timeout(Duration::from_secs(1))
            .map_err(|_| "repaint mailbox unavailable")?;
        repaint.send(()).map_err(|_| "could not request the post-drag frame")?;
        let deadline = gui::clock::current_time().saturating_add(Duration::from_secs(3));
        while gui::clock::current_time() < deadline {
            if std::fs::read_to_string(&trace).is_ok_and(|trace| repaint_submitted(&trace)) {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        Err("post-drag repaint did not submit a frame")
    }

    fn repaint_submitted(trace: &str) -> bool {
        let mut after = trace.lines().skip_while(|line| !line.contains(" obs mail "));
        after.any(|line| line.ends_with(" obs commit")) && after.any(|line| line.contains(" obs submitted "))
    }

    fn drag_edges(window: &ResizeWindow) -> Result<(), &'static str> {
        let pause = Duration::from_millis(47);
        for (edge, (dx, dy)) in EDGES
            .into_iter()
            .zip([(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)])
        {
            let [left, top, width, height] = window.frame();
            let x = left + width * 0.5 + dx * (width * 0.5 + 2.0);
            let y = top + height * 0.5 + dy * (height * 0.5 + 2.0);
            eprintln!("drag edge {edge}");
            if !window.post(ResizePointer::Down, x, y) {
                return Err("could not create mouse down");
            }
            for step in (1..=5).chain((0..5).rev()) {
                std::thread::sleep(pause);
                let offset = f64::from(step) * 7.0;
                if !window.post(ResizePointer::Drag, x + dx * offset, y + dy * offset) {
                    window.post(ResizePointer::Up, x, y);
                    return Err("could not create mouse drag");
                }
            }
            std::thread::sleep(pause);
            if !window.post(ResizePointer::Up, x, y) {
                return Err("could not create mouse up");
            }
            std::thread::sleep(pause);
        }
        Ok(())
    }

    struct Trace(PathBuf);

    impl Drop for Trace {
        fn drop(&mut self) {
            std::fs::remove_file(&self.0).ok();
        }
    }

    fn check() -> Result<(), String> {
        let trace = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/m10")
            .join(format!("live-resize-check-{}.log", std::process::id()));
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&trace)
            .map_err(|error| error.to_string())?;
        let trace = Trace(trace);
        let mut child = Command::new(std::env::current_exe().map_err(|error| error.to_string())?)
            .args(["--resize-check", "--native-resize-worker"])
            .env_remove("GUI_FIELD")
            .env_remove("GUI_REPLAY")
            .env("GUI_RECORD_INPUT", &trace.0)
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| error.to_string())?;
        let mut stderr = child.stderr.take().ok_or("missing worker output")?;
        let reader = std::thread::spawn(move || {
            let mut text = String::new();
            stderr.read_to_string(&mut text).map(|_| text)
        });
        let deadline = gui::clock::current_time().saturating_add(Duration::from_secs(24));
        let status = loop {
            if let Some(status) = child.try_wait().map_err(|error| error.to_string())? {
                break status;
            }
            if gui::clock::current_time() >= deadline {
                child.kill().ok();
                child.wait().ok();
                println!("FAIL native drag worker exceeded 24 seconds");
                return Err("native drag worker timed out".to_owned());
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        let stderr = reader
            .join()
            .map_err(|_| "worker output reader failed")?
            .map_err(|error| error.to_string())?;
        let trace = std::fs::read_to_string(&trace.0).map_err(|error| error.to_string())?;
        let exact = report(&stderr);
        let resumed = repaint_submitted(&trace);
        println!("{} frame presented after mouse-up", verdict(resumed));
        if exact && resumed && status.success() {
            Ok(())
        } else {
            Err("native live resize check failed".to_owned())
        }
    }

    fn verdict(ok: bool) -> &'static str {
        if ok { "PASS" } else { "FAIL" }
    }

    fn nanos(duration: &str) -> Option<f64> {
        [
            ("ns", 1.0),
            ("µs", 1_000.0),
            ("ms", 1_000_000.0),
            ("s", 1_000_000_000.0),
        ]
        .into_iter()
        .find_map(|(suffix, multiplier)| Some(duration.strip_suffix(suffix)?.parse::<f64>().ok()? * multiplier))
    }

    fn report(stderr: &str) -> bool {
        let mut counts = [0_u32; 4];
        let mut joined_counts = [0_u32; 4];
        let mut good = [true; 4];
        let mut edge = None;
        let mut longest_present_ns = 0.0_f64;
        let mut longest_handler_ns = 0.0_f64;
        let mut longest_split = ("0ns", "0ns", "0ns", "0ns");
        let mut budget_declines = 0_u32;
        let mut driver_failed = false;
        for line in stderr.lines() {
            if let Some(name) = line.strip_prefix("drag edge ") {
                edge = EDGES.iter().position(|edge| *edge == name);
            } else if let Some(row) = line.strip_prefix("resize (")
                && let Some(index) = edge
                && let Some(count) = counts.get_mut(index)
                && let Some(joined_count) = joined_counts.get_mut(index)
                && let Some(good) = good.get_mut(index)
            {
                *count = count.saturating_add(1);
                let (joined, bounded, pinned) = row
                    .split_once(" presented ")
                    .and_then(|(size, rest)| {
                        let (texture, rest) = rest.split_once(" wait ")?;
                        let (wait, rest) = rest.split_once(" present ")?;
                        let (present, rest) = rest.split_once(" flags ")?;
                        let (flags, rest) = rest.split_once(" total ")?;
                        let (total, rest) = rest.split_once(" bound ")?;
                        let (bound, layer) = rest.split_once(" pinned ")?;
                        let (layer, rest) = layer.split_once(" budget-decline ")?;
                        let (decline, cleanup) = rest.split_once(" cleanup ")?;
                        if decline == "true" {
                            budget_declines = budget_declines.saturating_add(1);
                        }
                        longest_present_ns = longest_present_ns.max(nanos(present)?);
                        let total_ns = nanos(total)?;
                        if total_ns > longest_handler_ns {
                            longest_handler_ns = total_ns;
                            longest_split = (wait, present, flags, cleanup);
                        }
                        Some((
                            texture == format!("Some(({size})") && layer.ends_with("live true"),
                            total_ns <= nanos(bound)?,
                            layer.starts_with("true "),
                        ))
                    })
                    .unwrap_or_default();
                let ok = joined && bounded && pinned;
                let transaction = if joined {
                    *joined_count = joined_count.saturating_add(1);
                    "presented in transaction"
                } else {
                    "missed transaction"
                };
                println!("{} {transaction} resize ({row}", verdict(ok));
                *good &= ok;
            } else if line.starts_with("steady resize overhead ") {
                println!("{line}");
            } else if line.starts_with("drag driver error:") {
                eprintln!("{line}");
                driver_failed = true;
            }
        }
        let mut pass = !driver_failed;
        for (((edge, count), joined), exact) in EDGES.into_iter().zip(counts).zip(joined_counts).zip(good) {
            let ok = exact && count >= 2;
            println!(
                "{} {edge} edge: {joined}/{count} AppKit sizes presented in transaction",
                verdict(ok)
            );
            pass &= ok;
        }
        let (wait, present, flags, cleanup) = longest_split;
        println!(
            "Longest present {:.3} ms. Longest handler {:.3} ms (wait {wait}, present {present}, enable flags {flags}, cleanup {cleanup}). Budget declines {budget_declines}.",
            longest_present_ns / 1_000_000.0,
            longest_handler_ns / 1_000_000.0
        );
        pass
    }
}
