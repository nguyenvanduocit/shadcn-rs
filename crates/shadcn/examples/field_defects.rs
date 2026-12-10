//! FIELD-ACCEPT. Click a defect to exercise it. Scroll the list after enabling reshape.
#[path = "../../gui-telemetry/tests/support/field_defects.rs"]
mod defects;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

#[expect(
    clippy::disallowed_methods,
    reason = "a failed native acceptance check has a nonzero exit"
)]
fn fail(message: &str) -> ! {
    eprintln!("FIELD-ACCEPT failed: {message}");
    std::process::exit(1)
}

fn main() {
    let Some(dir) = std::env::var_os("FIELD_ACCEPT_DIR") else {
        fail("set FIELD_ACCEPT_DIR to a fresh folder under the agent target directory");
    };
    let redraw = Arc::new(defects::Redraw::default());
    let observer = Arc::clone(&redraw);
    let fired = Arc::new(AtomicU8::new(0));
    let saw_gesture = Arc::new(AtomicBool::new(false));
    #[cfg(target_os = "macos")]
    if std::env::args_os().any(|arg| arg == "--resize-check") {
        drive(Arc::clone(&fired), Arc::clone(&saw_gesture));
    }
    let options = gui::RunOptions::default().on_frame(Some(gui::FrameObserver::new(move |report| {
        let bits = report.record.encode()[256];
        if report.number == 2 && bits & 1 != 0 {
            eprintln!("startup frame: {report}");
        }
        if report.number > 2 {
            fired.fetch_or(bits, Ordering::Relaxed);
        }
        observer.after_frame();
    })));
    let options = if std::env::args_os().any(|arg| arg == "--resize-check") {
        options.on_input(Some(gui::observe::InputObserver::new(move |input| {
            if let Some(gesture) = input.gesture {
                saw_gesture.store(gesture.frames > 0 && gesture.distance > 0.0, Ordering::Relaxed);
                eprintln!(
                    "native scroll gesture: {} frames, {} px",
                    gesture.frames, gesture.distance
                );
            }
        })))
    } else {
        options
    };
    let config = shadcn::telemetry::Config::new(gui::field::App::new("field-obs-check", "1"), dir);
    let config = match std::env::var_os("FIELD_ACCEPT_LOCAL_PORT") {
        Some(port) => {
            let Some(port) = port.to_str().and_then(|s| s.parse::<u16>().ok()) else {
                fail("FIELD_ACCEPT_LOCAL_PORT must be a local TCP port");
            };
            config
                .endpoint(format!("http://127.0.0.1:{port}/api/v2"))
                .client_token("local-test")
                .rum_application("local-test")
                .rum_token("local-test")
        }
        None => config
            .client_token(shadcn::telemetry::SHARED_CLIENT_TOKEN)
            .rum_application(shadcn::telemetry::SHARED_RUM_APPLICATION)
            .rum_token(shadcn::telemetry::SHARED_CLIENT_TOKEN),
    };
    shadcn::run_with(
        "Field acceptance",
        move |_events| move || defects::view(redraw),
        options,
        config,
    )
}

#[cfg(target_os = "macos")]
#[expect(
    clippy::disallowed_methods,
    reason = "the process-local AppKit test driver runs outside the app's UI scope"
)]
fn drive(fired: Arc<AtomicU8>, saw_gesture: Arc<AtomicBool>) {
    use gui_display::{ResizePointer, ScrollPhase};
    use std::time::Duration;
    let window = gui_display::use_mouse_resize_check();
    std::thread::spawn(move || {
        let Ok(Some(window)) = window.recv_timeout(Duration::from_secs(30)) else {
            fail("native test window did not open");
        };
        let [left, top, _, _] = window.frame();
        let x = left + 60.0;
        let click = |row: u32| {
            let y = top + 28.0 + f64::from(row) * 36.0 + 16.0;
            window.post(ResizePointer::Down, x, y) && window.post(ResizePointer::Up, x, y)
        };
        let pause = || std::thread::sleep(Duration::from_millis(100));
        // Leave a frame between switches so each reported charge belongs to its edit.
        for row in [2, 1, 3, 3, 3, 3, 3, 0] {
            if !click(row) {
                fail(&format!("native content click failed at row {row}"));
            }
            pause();
        }
        use ScrollPhase::{Began, Changed, Ended, None};
        for (phase, momentum, dy) in std::iter::once((Began, None, -6))
            .chain(std::iter::repeat_n((Changed, None, -6), 110))
            .chain([
                (Ended, None, 0),
                (None, Began, -4),
                (None, Changed, -2),
                (None, Ended, 0),
            ])
        {
            if !window.wheel(phase, momentum, x, top + 230.0, dy) {
                fail(&format!("native wheel failed at {phase:?}/{momentum:?}"));
            }
            std::thread::sleep(Duration::from_millis(8));
        }
        std::thread::sleep(Duration::from_secs(6));
        let bits = fired.load(Ordering::Relaxed);
        if bits & 39 != 39 || !saw_gesture.load(Ordering::Relaxed) {
            fail(&format!(
                "observed bits {bits}, completed gesture {}",
                saw_gesture.load(Ordering::Relaxed)
            ));
        }
        eprintln!("FIELD-ACCEPT native detector bits {bits}, completed scroll");
        window.finish();
    });
}
