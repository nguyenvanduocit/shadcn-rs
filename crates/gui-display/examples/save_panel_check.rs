//! `cargo run -p gui-display --example save_panel_check` shows macOS's real
//! save panel a few times and closes it itself: the suggested name is in its
//! field, a cancel gives no path, an accept gives the path and writes
//! nothing, and a second chooser is refused while one shows. PASS or FAIL,
//! in a few seconds.

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("the save panel check requires macOS");
}

#[cfg(target_os = "macos")]
fn main() {
    let Some(mtm) = objc2::MainThreadMarker::new() else {
        return;
    };
    let app = objc2_app_kit::NSApplication::sharedApplication(mtm);
    std::thread::spawn(|| match mac::check() {
        Ok(()) => {
            println!("PASS");
            std::process::exit(0);
        }
        Err(why) => {
            println!("FAIL: {why}");
            std::process::exit(1);
        }
    });
    app.run();
}

#[cfg(target_os = "macos")]
mod mac {
    use std::path::{Path, PathBuf};
    use std::sync::mpsc::{Receiver, channel};
    use std::time::Duration;

    use block2::RcBlock;
    use gui_display::pick::{Ask, Picked, Source, pick};
    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, MainThreadOnly as _};
    use objc2_app_kit::{NSApplication, NSEvent, NSEventModifierFlags, NSEventType, NSSavePanel};
    use objc2_foundation::{NSOperationQueue, NSPoint, NSString, NSURL};

    const WAIT: Duration = Duration::from_secs(5);

    /// A process without a bundle takes no keys until it is an app with
    /// windows (`NSApplicationActivationPolicyRegular`, 0) and in front.
    #[expect(unsafe_code, reason = "sets the app's activation policy, in a check")]
    fn come_forward(app: &NSApplication) {
        // SAFETY: `- (BOOL)setActivationPolicy:(NSApplicationActivationPolicy)`,
        // an `NSInteger` enum, on the main thread.
        let _changed: bool = unsafe { objc2::msg_send![app, setActivationPolicy: 0_isize] };
        #[expect(
            deprecated,
            reason = "`activate` asks the app in front, which has not yielded to a check"
        )]
        app.activateIgnoringOtherApps(true);
    }

    pub fn check() -> Result<(), String> {
        let dir = std::env::temp_dir().join(format!("save-panel-check-{}", std::process::id()));
        // Fails if it is there already: the folder is removed below.
        std::fs::create_dir(&dir).map_err(|e| e.to_string())?;
        let checked = cases(&dir);
        std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
        checked
    }

    fn cases(dir: &Path) -> Result<(), String> {
        on_main(|mtm| come_forward(&NSApplication::sharedApplication(mtm)))?;
        std::thread::sleep(Duration::from_millis(500));
        let first = ask(Ask::Save("Report 2026.pdf".to_owned()))?;
        let name = panel(|p| p.nameFieldStringValue().to_string())?;
        same("the suggested name", &name, &"Report 2026.pdf".to_owned())?;
        let second = answer(&ask(Ask::Files(Source::Files))?)?;
        same(
            "a second chooser",
            &second,
            &Err("a file chooser is already open".to_owned()),
        )?;
        panel(cancel)?;
        same("a cancel", &answer(&first)?, &Ok(Vec::new()))?;

        let saved = accept(dir, "Notes.txt")?;
        same("an accept", &saved, &Ok(vec![dir.join("Notes.txt")]))?;
        if dir.join("Notes.txt").exists() {
            return Err("the panel wrote the file itself".to_owned());
        }
        // What AppKit makes of a name with a slash is its own: said, not judged.
        println!("a name with a slash gives {:?}", accept(dir, "a/b.txt")?);
        Ok(())
    }

    /// The answer of a save panel in `dir` accepted as it shows.
    fn accept(dir: &Path, name: &str) -> Result<Picked, String> {
        let asked = ask(Ask::Save(name.to_owned()))?;
        let dir = dir.to_string_lossy().into_owned();
        panel(move |p| {
            p.setDirectoryURL(Some(&NSURL::fileURLWithPath(&NSString::from_str(&dir))));
        })?;
        std::thread::sleep(Duration::from_millis(500));
        if !on_main(|mtm| NSApplication::sharedApplication(mtm).isActive())? {
            return Err("the check is not in front, so no key reaches the panel (is the screen locked?)".to_owned());
        }
        panel(ok)?;
        // The temporary folder is behind a link (`/var`), which the panel follows.
        Ok(answer(&asked)?.map(|paths| paths.into_iter().map(unprivate).collect()))
    }

    fn unprivate(path: PathBuf) -> PathBuf {
        path.strip_prefix("/private")
            .map(|p| Path::new("/").join(p))
            .unwrap_or(path)
    }

    fn same<T: PartialEq + std::fmt::Debug>(what: &str, got: &T, want: &T) -> Result<(), String> {
        if got == want {
            println!("{what}: {got:?}");
            Ok(())
        } else {
            Err(format!("{what} gave {got:?}, not {want:?}"))
        }
    }

    /// `ask` shown from the main thread, and where its answer comes.
    fn ask(ask: Ask) -> Result<Receiver<Picked>, String> {
        let (tx, rx) = channel();
        on_main(move |_| {
            pick(ask, move |picked| {
                tx.send(picked).ok();
            });
        })?;
        Ok(rx)
    }

    fn answer(rx: &Receiver<Picked>) -> Result<Picked, String> {
        rx.recv_timeout(WAIT).map_err(|_| "no answer came".to_owned())
    }

    /// `f` of the save panel on screen, once there is one.
    fn panel<T: Send + 'static>(f: impl Fn(&NSSavePanel) -> T + Send + Clone + 'static) -> Result<T, String> {
        for _ in 0..50 {
            let f = f.clone();
            let found = on_main(move |mtm| {
                let windows = NSApplication::sharedApplication(mtm).windows();
                let shown: Option<Retained<NSSavePanel>> =
                    windows.iter().filter(|w| w.isVisible()).find_map(|w| w.downcast().ok());
                shown.map(|p| f(&p))
            })?;
            if let Some(found) = found {
                return Ok(found);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        Err("no save panel showed".to_owned())
    }

    /// What `f` gives on the main thread.
    #[expect(unsafe_code, reason = "queues a block on the main queue, in a check")]
    fn on_main<T: Send + 'static>(f: impl FnOnce(MainThreadMarker) -> T + Send + 'static) -> Result<T, String> {
        let (tx, rx) = channel();
        let f = std::cell::Cell::new(Some(f));
        let block = RcBlock::new(move || {
            if let (Some(mtm), Some(f)) = (MainThreadMarker::new(), f.take()) {
                tx.send(f(mtm)).ok();
            }
        });
        // SAFETY: the block must be sendable: it holds a `Send` closure and a
        // `Send` sender, and the main queue calls it once.
        unsafe { NSOperationQueue::mainQueue().addOperationWithBlock(&block) };
        rx.recv_timeout(WAIT)
            .map_err(|_| "the main thread did not answer".to_owned())
    }

    /// Return in the panel, which presses its save button. In this process's
    /// own queue, so no other app can get it. (`ok:` throws "not implemented".)
    fn ok(panel: &NSSavePanel) {
        let app = NSApplication::sharedApplication(panel.mtm());
        let key = NSString::from_str("\r");
        for kind in [NSEventType::KeyDown, NSEventType::KeyUp] {
            let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
                kind,
                NSPoint::ZERO,
                NSEventModifierFlags::empty(),
                0.0,
                panel.windowNumber(),
                None,
                &key,
                &key,
                false,
                36,
            );
            if let Some(event) = event {
                app.postEvent_atStart(&event, false);
            }
        }
    }

    /// Press the panel's cancel button.
    #[expect(unsafe_code, reason = "presses a panel's button, in a check")]
    fn cancel(panel: &NSSavePanel) {
        // SAFETY: an action with no sender, on the main thread.
        unsafe { panel.cancel(None) };
    }
}
