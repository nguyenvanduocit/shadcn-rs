//! `cargo run -p gui --features testing --example live_window_drag`: the
//! D290 live check of WINDOW-DRAG (D464, D465) on macOS, with probes 1 and
//! 2 of the research note (`docs/research-2026-12-16-window-drag.md` §5.1,
//! §6.4, §9.5). PASS or FAIL per line, nonzero exit on any FAIL, under a
//! minute.
//!
//! One worker process per title bar (`Transparent`, then `Unified`). Its
//! window has, in the title-bar strip, a title row marked `window_drag`, an
//! unmarked stretch, and a pane header with a drag handler; below, a button
//! that opens a light-dismiss popover. The root logs every press that
//! reaches the app.
//!
//! - Tier A (always): events posted to the app's queue. The window server
//!   moves no window for them, so it proves routing: what reaches the UI,
//!   that `performWindowDragWithEvent:` got the press itself (mismatches
//!   0), the double click, rung 1 installed (probe 1's strip clicks, probe
//!   2's call from winit's dispatch).
//! - Tier B (when this process may post HID events, the Accessibility
//!   grant): real pointer drags. `windowWillMove:` arrives and the frame
//!   moves by the drag within 1 pt; the strip and the pane header leave it
//!   still; a quick drag moves it too. Without the grant tier B prints FAIL
//!   naming it: it never skips.

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("The window drag check requires macOS");
}

#[cfg(target_os = "macos")]
fn main() -> Result<(), String> {
    mac::run()
}

#[cfg(target_os = "macos")]
mod mac {
    use std::io::Read;
    use std::process::{Command, Stdio};
    use std::sync::mpsc;
    use std::sync::{Arc, Mutex, PoisonError};
    use std::time::Duration;

    use gui::component::show;
    use gui::prelude::*;
    use gui::window::{TitleBar, WindowHooks};
    use gui::{Dismiss, Layer, Positioning, Signal, deferred, div};
    use gui_display::{DoubleClickAction, ResizePointer, ResizeWindow};

    const PAUSE: Duration = Duration::from_millis(40);
    /// The title row, the unmarked strip and the pane header, in content
    /// points from the left (each 140 wide).
    const ROW_X: f64 = 150.0;
    const STRIP_X: f64 = 300.0;
    const PANE_X: f64 = 470.0;

    type Log = Arc<Mutex<Vec<String>>>;

    pub fn run() -> Result<(), String> {
        let args: Vec<String> = std::env::args().collect();
        match args.iter().position(|a| a == "--drag-worker") {
            Some(i) => worker(args.get(i.saturating_add(1)).map(String::as_str) == Some("unified")),
            None => check(),
        }
    }

    fn note(log: &Log, line: String) {
        log.lock().unwrap_or_else(PoisonError::into_inner).push(line);
    }

    fn taken(log: &Log) -> Vec<String> {
        std::mem::take(&mut *log.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn view(log: Log, strip: f32) -> gui::Element {
        let open = Signal::new(false);
        let root_log = Arc::clone(&log);
        let pane_log = Arc::clone(&log);
        let popover_log = Arc::clone(&log);
        let strip_box = |x: f32| {
            div()
                .position(Position::Absolute)
                .left(x)
                .top(0.)
                .width(140.)
                .height(strip)
        };
        div()
            .size(pct(100.0))
            .position(Position::Relative)
            .background(gui::Color::hex(0x293751))
            .on_mouse_down(move |e| {
                let (x, y) = e.window_position;
                note(&root_log, format!("press {x:.0} {y:.0}"));
            })
            .child(strip_box(80.).background(gui::Color::hex(0xf1d08e)).window_drag(true))
            .child(
                strip_box(400.)
                    .background(gui::Color::hex(0x236443))
                    .on_drag(move |e| note(&pane_log, format!("pane {:?}", e.phase))),
            )
            .child(
                div()
                    .position(Position::Absolute)
                    .left(20.)
                    .top(strip + 60.)
                    .width(80.)
                    .height(30.)
                    .background(gui::Color::hex(0x8e9bf1))
                    .on_click(move |_| open.set(true)),
            )
            .child(show(
                move || open.get(),
                move || {
                    let log = Arc::clone(&popover_log);
                    deferred(
                        Positioning::At {
                            x: 20.,
                            y: strip + 100.,
                        },
                        div()
                            .width(120.)
                            .height(80.)
                            .background(gui::Color::hex(0xeeeeee))
                            .layer(Layer::new().on_dismiss(move |_| {
                                note(&log, "popover closed".to_owned());
                                open.set(false);
                                Dismiss::Close
                            })),
                    )
                },
            ))
            .into_element()
    }

    fn worker(unified: bool) -> Result<(), String> {
        let window = gui_display::use_mouse_resize_check();
        let log: Log = Arc::default();
        let strip = if unified { 52.0 } else { 28.0 };
        let action = gui_display::double_click_action(std::env::var("WINDOW_DRAG_DOUBLE_CLICK").ok().as_deref());
        let driver_log = Arc::clone(&log);
        std::thread::Builder::new()
            .name("window drag driver".to_owned())
            .spawn(move || {
                let Some(w) = window.recv_timeout(Duration::from_secs(10)).ok().flatten() else {
                    println!("FAIL the AppKit window was not found");
                    return;
                };
                // The first frames, so the hit tables are on screen.
                std::thread::sleep(Duration::from_millis(800));
                drive(&w, &driver_log, f64::from(strip), unified, action);
                w.finish();
            })
            .map_err(|e| e.to_string())?;
        let ui_log = Arc::clone(&log);
        gui::app::run_until_closed_with(
            "Live window drag",
            move || move || view(ui_log, strip),
            gui::app::RunOptions::default(),
            WindowHooks::default().title_bar(if unified {
                TitleBar::Unified
            } else {
                TitleBar::Transparent
            }),
        )
    }

    fn verdict(ok: bool) -> &'static str {
        if ok { "PASS" } else { "FAIL" }
    }

    /// Press at `from` (content points), move by `by` in steps, release.
    fn drag(w: &ResizeWindow, from: (f64, f64), by: (f64, f64), hid: bool) -> bool {
        let [left, top, ..] = w.frame();
        let (x, y) = (left + from.0, top + from.1);
        let post = |phase, px, py| {
            if hid {
                w.hid(phase, px, py, 1)
            } else {
                w.post(phase, px, py)
            }
        };
        let mut ok = post(ResizePointer::Down, x, y);
        for step in 1..=6 {
            std::thread::sleep(PAUSE);
            let t = f64::from(step) / 6.0;
            ok &= post(ResizePointer::Drag, x + by.0 * t, y + by.1 * t);
        }
        std::thread::sleep(PAUSE);
        ok &= post(ResizePointer::Up, x + by.0, y + by.1);
        std::thread::sleep(Duration::from_millis(250));
        ok
    }

    fn click(w: &ResizeWindow, at: (f64, f64), clicks: isize) -> bool {
        let [left, top, ..] = w.frame();
        let (x, y) = (left + at.0, top + at.1);
        w.click(ResizePointer::Down, x, y, clicks) && w.click(ResizePointer::Up, x, y, clicks)
    }

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1.0
    }

    fn drive(w: &ResizeWindow, log: &Log, strip: f64, unified: bool, action: DoubleClickAction) {
        let mode = if unified { "unified" } else { "transparent" };
        let mid = strip / 2.0;
        // 8. Rung 1 installed and the window movable.
        println!(
            "{} {mode}: isMovable {} and the strip owned by the app (rung 1, mouseDownCanMoveWindow NO) {}",
            verdict(w.movable() && w.strip_owned()),
            w.movable(),
            w.strip_owned()
        );

        // Tier A: app-queue events.
        let counts = gui_display::drag_counts();
        taken(log);
        let posted = drag(w, (ROW_X, mid), (120.0, 80.0), false);
        let after = gui_display::drag_counts();
        let reached = taken(log);
        println!(
            "{} {mode} A1: a press on the title row went to the window server ({} drag, {} mismatches), not the app ({reached:?})",
            verdict(
                posted
                    && after.moved == counts.moved.saturating_add(1)
                    && after.mismatches == counts.mismatches
                    && reached.is_empty()
            ),
            after.moved.saturating_sub(counts.moved),
            after.mismatches.saturating_sub(counts.mismatches)
        );

        let before = w.frame();
        let posted = drag(w, (STRIP_X, mid), (120.0, 80.0), false);
        let reached = taken(log);
        let still = gui_display::drag_counts().moved == after.moved;
        println!(
            "{} {mode} A2{}: a press on the unmarked strip reached the app ({reached:?}) and moved nothing",
            verdict(posted && still && reached.iter().any(|l| l.starts_with("press")) && w.frame() == before),
            if unified {
                " (probe 1: Unified strip clicks reach the view)"
            } else {
                ""
            }
        );

        let posted = drag(w, (PANE_X, mid), (60.0, 0.0), false);
        let reached = taken(log);
        let phases = ["pane Start", "pane Move", "pane End"]
            .iter()
            .all(|p| reached.iter().any(|l| l == p));
        println!(
            "{} {mode} A3: the pane header's drag ran start, move and end ({reached:?})",
            verdict(posted && phases && gui_display::drag_counts().moved == after.moved)
        );

        // 5. A burst: the verdict is the press's own point, never a stale one.
        let [left, top, ..] = w.frame();
        let moved = gui_display::drag_counts().moved;
        let (pane, row) = ((left + PANE_X, top + mid), (left + ROW_X, top + mid));
        let burst = w.post(ResizePointer::Move, pane.0, pane.1)
            && w.post(ResizePointer::Move, row.0, row.1)
            && w.post(ResizePointer::Down, row.0, row.1)
            && w.post(ResizePointer::Up, row.0, row.1);
        std::thread::sleep(Duration::from_millis(250));
        let reached = taken(log);
        let to_row = gui_display::drag_counts().moved == moved.saturating_add(1) && reached.is_empty();
        let burst = burst
            && w.post(ResizePointer::Move, row.0, row.1)
            && w.post(ResizePointer::Move, pane.0, pane.1)
            && w.post(ResizePointer::Down, pane.0, pane.1)
            && w.post(ResizePointer::Drag, pane.0 + 20.0, pane.1)
            && w.post(ResizePointer::Up, pane.0 + 20.0, pane.1);
        std::thread::sleep(Duration::from_millis(250));
        let reached = taken(log);
        let to_pane =
            reached.iter().any(|l| l == "pane Start") && gui_display::drag_counts().moved == moved.saturating_add(1);
        println!(
            "{} {mode} A5: a burst from the pane header onto the row drags the window, the reverse burst gives the pane its press",
            verdict(burst && to_row && to_pane)
        );

        // 6. A light-dismiss popover open: the first press closes it.
        let opened = click(w, (60.0, strip + 75.0), 1);
        std::thread::sleep(Duration::from_millis(300));
        taken(log);
        let moved = gui_display::drag_counts().moved;
        let first = drag(w, (ROW_X, mid), (10.0, 0.0), false);
        let closed = taken(log).iter().any(|l| l == "popover closed");
        let kept = gui_display::drag_counts().moved == moved;
        let second = drag(w, (ROW_X, mid), (10.0, 0.0), false);
        let then = gui_display::drag_counts().moved == moved.saturating_add(1);
        println!(
            "{} {mode} A6: with a popover open the first press on the row closes it and moves nothing; the next one drags",
            verdict(opened && first && second && closed && kept && then)
        );

        // Tier B: real pointer drags at the HID tap.
        if gui_display::may_post_hid_events() {
            tier_b(w, log, mode, mid);
        } else {
            println!(
                "FAIL {mode} B: posting HID events needs the Accessibility permission for this terminal (System Settings > Privacy & Security > Accessibility); tier B did not run"
            );
        }

        // 4. The double click, last: it may minimize the window.
        let counts = gui_display::drag_counts();
        let before = w.frame();
        let posted = click(w, (ROW_X, mid), 1) && click(w, (ROW_X, mid), 2);
        std::thread::sleep(Duration::from_millis(700));
        let asked = gui_display::drag_counts().double_clicks == counts.double_clicks.saturating_add(1);
        let reached = taken(log);
        let done = match action {
            DoubleClickAction::Zoom => {
                let zoomed = w.frame() != before;
                let restored = click(w, (ROW_X, mid), 1) && click(w, (ROW_X, mid), 2);
                std::thread::sleep(Duration::from_millis(700));
                zoomed && restored
            }
            DoubleClickAction::Nothing => w.frame() == before,
            DoubleClickAction::Minimize => true,
        };
        println!(
            "{} {mode} A4: a double click on the title row did {action:?} (the system setting), on a later turn, and reached no handler ({reached:?})",
            verdict(posted && asked && done && reached.is_empty())
        );

        let counts = gui_display::drag_counts();
        println!(
            "{} {mode}: no press dispatched later than judged ({} mismatches over the run)",
            verdict(counts.mismatches == 0),
            counts.mismatches
        );
    }

    fn tier_b(w: &ResizeWindow, log: &Log, mode: &str, mid: f64) {
        let (will, _) = w.moves();
        let [x0, y0, ..] = w.frame();
        let posted = drag(w, (ROW_X, mid), (120.0, 80.0), true);
        std::thread::sleep(Duration::from_millis(300));
        let [x1, y1, ..] = w.frame();
        let (will_after, _) = w.moves();
        println!(
            "{} {mode} B1: dragging the title row by (+120, +80) moved the window by ({:+.1}, {:+.1}), windowWillMove {}",
            verdict(posted && near(x1 - x0, 120.0) && near(y1 - y0, 80.0) && will_after > will),
            x1 - x0,
            y1 - y0,
            will_after.saturating_sub(will)
        );
        drag(w, (ROW_X, mid), (-120.0, -80.0), true);
        taken(log);
        for (line, x, what) in [("B2", STRIP_X, "the unmarked strip"), ("B3", PANE_X, "the pane header")] {
            let before = w.frame();
            let (will, _) = w.moves();
            let posted = drag(w, (x, mid), (120.0, 80.0), true);
            let still = w.frame() == before && w.moves().0 == will;
            let reached = !taken(log).is_empty();
            println!(
                "{} {mode} {line}: dragging {what} left the window where it was and reached the app",
                verdict(posted && still && reached)
            );
        }
        // §9.3: a quick press and drag, no pause between the events.
        let (will, _) = w.moves();
        let [left, top, ..] = w.frame();
        let (x, y) = (left + ROW_X, top + mid);
        let mut posted = w.hid(ResizePointer::Down, x, y, 1);
        for step in 1..=8 {
            posted &= w.hid(ResizePointer::Drag, x + f64::from(step) * 5.0, y, 1);
        }
        posted &= w.hid(ResizePointer::Up, x + 40.0, y, 1);
        std::thread::sleep(Duration::from_millis(400));
        println!(
            "{} {mode} B4: a quick drag of the title row began a window move (windowWillMove {})",
            verdict(posted && w.moves().0 > will),
            w.moves().0.saturating_sub(will)
        );
        drag(w, (ROW_X, mid), (-40.0, 0.0), true);
        taken(log);
    }

    /// The system's title-bar double-click setting, as `defaults` reads it.
    fn double_click_setting() -> Option<String> {
        let out = Command::new("defaults")
            .args(["read", "-g", "AppleActionOnDoubleClick"])
            .output()
            .ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
    }

    fn check() -> Result<(), String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let setting = double_click_setting();
        let mut pass = true;
        for mode in ["transparent", "unified"] {
            let mut command = Command::new(&exe);
            command
                .args(["--resize-check", "--drag-worker", mode])
                .env_remove("GUI_FIELD")
                .env_remove("GUI_REPLAY")
                .stdout(Stdio::piped())
                .stderr(Stdio::null());
            if let Some(s) = &setting {
                command.env("WINDOW_DRAG_DOUBLE_CLICK", s);
            }
            let mut child = command.spawn().map_err(|e| e.to_string())?;
            let mut stdout = child.stdout.take().ok_or("missing worker output")?;
            let (send, receive) = mpsc::channel();
            std::thread::spawn(move || {
                let mut text = String::new();
                send.send(stdout.read_to_string(&mut text).map(|_| text)).ok();
            });
            let deadline = gui::clock::current_time().saturating_add(Duration::from_secs(25));
            let status = loop {
                if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
                    break Some(status);
                }
                if gui::clock::current_time() >= deadline {
                    child.kill().ok();
                    child.wait().ok();
                    break None;
                }
                std::thread::sleep(Duration::from_millis(20));
            };
            let text = receive
                .recv_timeout(Duration::from_secs(2))
                .ok()
                .and_then(Result::ok)
                .unwrap_or_default();
            print!("{text}");
            let lines = text.lines().filter(|l| l.starts_with("PASS") || l.starts_with("FAIL"));
            let (count, failed) = lines.fold((0_u32, false), |(n, f), l| {
                (n.saturating_add(1), f || l.starts_with("FAIL"))
            });
            let finished = status.is_some_and(|s| s.success());
            if !finished {
                println!("FAIL {mode}: the worker did not finish in 25 seconds or exited with an error");
            }
            if count == 0 {
                println!("FAIL {mode}: the worker printed no verdict");
            }
            pass &= finished && count > 0 && !failed;
        }
        println!("{} live window drag", verdict(pass));
        if pass {
            Ok(())
        } else {
            Err("live window drag check failed".to_owned())
        }
    }
}
