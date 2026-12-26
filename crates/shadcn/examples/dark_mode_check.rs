//! On macOS, run `cargo run -p shadcn --example dark_mode_check`.
//!
//! A window under `ThemeMode::System` opens in a dark system: its first frame must be dark. The system then turns
//! light, and dark again, and the window must follow each time. Only this process is told so (a launch argument, then
//! `NSApp.appearance`): the Mac's own setting is neither read nor changed. PASS or FAIL, in a few seconds.

#[cfg(not(target_os = "macos"))]
fn main() -> std::process::ExitCode {
    eprintln!("FAIL the dark mode check requires macOS");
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
    reason = "the live OS check drives a real window from a thread and a child process"
)]
mod mac {
    use std::sync::mpsc::{Receiver, channel};
    use std::time::Duration;

    use gui::{div, prelude::*};
    use shadcn::{Scheme, Theme, ThemeMode, design::VEGA, install, theme::ColorRole, use_theme};

    const WAIT: Duration = Duration::from_secs(15);
    /// What a user default is for this process alone.
    const DARK: [&str; 2] = ["-AppleInterfaceStyle", "Dark"];

    #[expect(
        clippy::disallowed_types,
        reason = "the window is a child, started with its own launch argument"
    )]
    pub fn run() -> Result<(), String> {
        if std::env::args().any(|a| a == DARK[0]) {
            return window();
        }
        let me = std::env::current_exe().map_err(|e| e.to_string())?;
        let ended = std::process::Command::new(me)
            .args(DARK)
            .status()
            .map_err(|e| e.to_string())?;
        ended
            .success()
            .then_some(())
            .ok_or_else(|| "the window did not follow".to_owned())
    }

    fn window() -> Result<(), String> {
        let (paint, painted) = channel();
        let (frame, frames) = channel();
        let options = gui::RunOptions::default().on_frame(Some(gui::FrameObserver::new(move |_| {
            frame.send(()).ok();
        })));
        std::thread::spawn(move || match follow(&painted, &frames) {
            Ok(()) => {
                println!("PASS");
                std::process::exit(0);
            }
            Err(why) => {
                eprintln!("FAIL {why}");
                std::process::exit(1);
            }
        });
        gui::run_until_closed(
            "Dark mode check",
            move || {
                move || {
                    install(Theme::default().mode(ThemeMode::System), VEGA);
                    let t = use_theme();
                    div()
                        .size(pct(100.0))
                        .background(move || {
                            paint.send(t.scheme()).ok();
                            t.color(ColorRole::Background)
                        })
                        .into_element()
                }
            },
            options,
        )
    }

    fn follow(painted: &Receiver<Scheme>, frames: &Receiver<()>) -> Result<(), String> {
        frames.recv_timeout(WAIT).map_err(|_| "no frame was drawn")?;
        let first: Vec<_> = painted.try_iter().collect();
        println!("up to the first frame, the background was read as {first:?}");
        // Every read, as a later frame may already have been drawn.
        if first.is_empty() || first.contains(&Scheme::Light) {
            return Err("the first frame was not dark".to_owned());
        }
        for (dark, want) in [(Some(false), Scheme::Light), (None, Scheme::Dark)] {
            gui_display::show_dark(dark);
            let got = painted.recv_timeout(WAIT);
            println!("the system turned {want:?}: the background was read as {got:?}");
            if got != Ok(want) {
                return Err(format!("the window did not turn {want:?}"));
            }
        }
        Ok(())
    }
}
