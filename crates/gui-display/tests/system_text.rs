//! What the system types into a winit window apart from keys, on the real
//! view (`gui_display::takes_text`): PASS or FAIL per line, nonzero exit on
//! any FAIL.
//!
//! The check calls the view as AppKit does: `selectedRange`, `setMarkedText:`
//! and `insertText:` outside a key press, as dictation and the emoji panel
//! do, and `keyDown:` with events of its own. No microphone, no event to the
//! system, no change of the input source; its window is never shown, so the
//! app in use keeps the focus. AppKit then runs no input method, so what the
//! accent menu of a held letter asks of the view is not checked here.

#[cfg(not(target_os = "macos"))]
fn main() {
    println!("system_text: skipped (macOS only)");
}

#[cfg(target_os = "macos")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    mac::run()
}

#[cfg(target_os = "macos")]
mod mac {
    use std::cell::RefCell;
    use std::time::{Duration, Instant};

    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, msg_send};
    use objc2_app_kit::{NSApplication, NSEvent, NSEventModifierFlags, NSEventType, NSView};
    use objc2_foundation::{NSNotFound, NSPoint, NSRange, NSString};
    use winit::application::ApplicationHandler;
    use winit::event::{ElementState, Ime, WindowEvent};
    use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
    use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS as _};
    use winit::window::{Window, WindowId};

    /// How long the events of a step may take to come.
    const SETTLE: Duration = Duration::from_millis(60);
    const NONE: NSRange = NSRange {
        location: NSNotFound.unsigned_abs(),
        length: 0,
    };

    /// What is done to the view, and what an input then has.
    type Step = (&'static str, fn(&Open), &'static str);

    const STEPS: &[Step] = &[
        ("with no input, there is no place to insert", |c| c.at(NONE), ""),
        ("with no input, inserted text goes nowhere", |c| c.insert("lost"), ""),
        (
            "with an input, there is a place to insert",
            |c| {
                c.takes(true);
                c.at(caret(0));
            },
            "",
        ),
        ("a key types", |c| c.key("7", 26, false), "7"),
        ("the emoji panel's text is typed once", |c| c.insert("😀"), "😀"),
        ("the key after it types", |c| c.key("8", 28, false), "8"),
        (
            "dictated words show as they come",
            |c| {
                c.mark("xin");
                c.at(caret(3));
                c.mark("xin chào");
            },
            "[xin chào]",
        ),
        (
            "the dictated phrase is typed once",
            |c| {
                c.insert("xin chào");
                c.at(caret(0));
            },
            "xin chào",
        ),
        ("the key after it types", |c| c.key("9", 25, false), "9"),
        (
            "a second phrase, after an open composition",
            |c| {
                c.mark("viê");
                c.insert("việt");
                c.mark("nam");
                c.insert("nam");
            },
            "việtnam",
        ),
        (
            "an emoji ends an open composition",
            |c| {
                c.mark("vie");
                c.insert("😀");
            },
            "😀",
        ),
        ("the key after it types", |c| c.key("7", 26, false), "7"),
        (
            "a line break said first does not take the words",
            |c| {
                c.mark("\nchào");
                c.insert("\nchào");
            },
            "chào",
        ),
        (
            "a line break alone types nothing, and ends what was composed",
            |c| {
                c.mark("\n");
                c.insert("\n");
            },
            "",
        ),
        (
            "a word the app typed as it ended it is not typed again",
            |c| {
                c.mark("việt");
                c.ended();
                c.insert("việt");
            },
            "",
        ),
        ("what comes after that is typed", |c| c.insert("việt"), "việt"),
        (
            "nor is another text lost for it",
            |c| {
                c.mark("việt");
                c.ended();
                c.insert("😀");
            },
            "😀",
        ),
        ("nothing inserted types nothing", |c| c.insert(""), ""),
        (
            "a held letter repeats",
            |c| {
                c.key("a", 0, false);
                for _ in 0..4 {
                    c.key("a", 0, true);
                }
            },
            "aaaaa",
        ),
        (
            "when the input is left, there is no place",
            |c| {
                c.takes(false);
                c.at(NONE);
                c.insert("lost");
            },
            "",
        ),
    ];

    fn caret(at: usize) -> NSRange {
        NSRange::new(at, 0)
    }

    pub fn run() -> Result<(), Box<dyn std::error::Error>> {
        let mut event_loop = EventLoop::builder();
        event_loop
            .with_activation_policy(ActivationPolicy::Accessory)
            .with_activate_ignoring_other_apps(false);
        let mut check = Check::default();
        event_loop.build()?.run_app(&mut check)?;
        if check.failed || check.step < STEPS.len() {
            Err("a line FAILED".into())
        } else {
            Ok(())
        }
    }

    /// An input's text as the window's events make it, and the steps' progress.
    #[derive(Default)]
    struct Check {
        open: Option<Open>,
        typed: String,
        composed: String,
        step: usize,
        until: Option<Instant>,
        failed: bool,
    }

    /// The open window, and what a step found wrong in it.
    struct Open {
        window: Window,
        view: Retained<NSView>,
        wrong: RefCell<Vec<String>>,
    }

    impl Open {
        fn new(event_loop: &ActiveEventLoop) -> Result<Self, Box<dyn std::error::Error>> {
            let mtm = MainThreadMarker::new().ok_or("not the main thread")?;
            let window = event_loop.create_window(Window::default_attributes().with_visible(false))?;
            window.set_ime_allowed(true);
            let windows = NSApplication::sharedApplication(mtm).windows();
            let view = windows
                .firstObject()
                .and_then(|w| w.contentView())
                .ok_or("the window has no view")?;
            Ok(Self {
                window,
                view,
                wrong: RefCell::default(),
            })
        }

        fn takes(&self, takes: bool) {
            gui_display::takes_text(u64::from(self.window.id()), takes);
        }

        /// The app ends the composition, as gui's window does.
        fn ended(&self) {
            self.takes(false);
            self.window.set_ime_allowed(false);
            self.window.set_ime_allowed(true);
            self.takes(true);
        }

        #[expect(unsafe_code, reason = "a test: asks the view as AppKit does")]
        fn at(&self, expected: NSRange) {
            // SAFETY: `- (NSRange)selectedRange` of NSTextInputClient.
            let at: NSRange = unsafe { msg_send![&*self.view, selectedRange] };
            if at != expected {
                self.wrong
                    .borrow_mut()
                    .push(format!("selectedRange {at:?}, not {expected:?}"));
            }
        }

        #[expect(unsafe_code, reason = "a test: inserts text as AppKit does")]
        fn insert(&self, text: &str) {
            let text = NSString::from_str(text);
            // SAFETY: `- (void)insertText:(id)string replacementRange:(NSRange)range`.
            unsafe { msg_send![&*self.view, insertText: &*text, replacementRange: NONE] }
        }

        #[expect(unsafe_code, reason = "a test: marks text as AppKit does")]
        fn mark(&self, text: &str) {
            let text = NSString::from_str(text);
            let end = caret(text.length());
            // SAFETY: `- (void)setMarkedText:(id)string selectedRange:(NSRange)selected replacementRange:(NSRange)range`.
            unsafe { msg_send![&*self.view, setMarkedText: &*text, selectedRange: end, replacementRange: NONE] }
        }

        fn key(&self, text: &str, code: u16, repeat: bool) {
            let text = NSString::from_str(text);
            let number = self.view.window().map_or(0, |w| w.windowNumber());
            for kind in [NSEventType::KeyDown, NSEventType::KeyUp] {
                if repeat && kind == NSEventType::KeyUp {
                    continue;
                }
                let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
                    kind, NSPoint::ZERO, NSEventModifierFlags::empty(), 0.0, number, None, &text, &text, repeat, code,
                );
                match event {
                    Some(event) if kind == NSEventType::KeyDown => self.view.keyDown(&event),
                    Some(event) => self.view.keyUp(&event),
                    None => self.wrong.borrow_mut().push("AppKit made no key event".to_owned()),
                }
            }
        }
    }

    impl ApplicationHandler for Check {
        fn resumed(&mut self, event_loop: &ActiveEventLoop) {
            match Open::new(event_loop) {
                Ok(open) => self.open = Some(open),
                Err(why) => {
                    println!("FAIL a window opens {why}");
                    event_loop.exit();
                }
            }
        }

        fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
            match event {
                WindowEvent::Ime(Ime::Preedit(text, _)) => self.composed = text,
                WindowEvent::Ime(Ime::Disabled) => self.composed.clear(),
                WindowEvent::Ime(Ime::Commit(text)) => {
                    self.composed.clear();
                    self.typed.push_str(&text);
                }
                WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                    self.typed.push_str(event.text.as_deref().unwrap_or_default());
                }
                _ => {}
            }
        }

        fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
            let (Some(open), Some((name, act, expected))) = (&self.open, STEPS.get(self.step)) else {
                return event_loop.exit();
            };
            let now = Instant::now();
            match self.until {
                None => {
                    act(open);
                    self.until = Some(now.checked_add(SETTLE).unwrap_or(now));
                }
                Some(until) if now >= until => {
                    let mut has = std::mem::take(&mut self.typed);
                    if !self.composed.is_empty() {
                        has = format!("{has}[{}]", self.composed);
                    }
                    let mut wrong = open.wrong.take();
                    if has != *expected {
                        wrong.push(format!("the input has {has:?}, not {expected:?}"));
                    }
                    self.failed |= !wrong.is_empty();
                    let verdict = if wrong.is_empty() { "PASS" } else { "FAIL" };
                    println!("{verdict} {name} {}", wrong.join("; "));
                    self.step = self.step.saturating_add(1);
                    self.until = None;
                }
                Some(_) => {}
            }
            event_loop.set_control_flow(self.until.map_or(ControlFlow::Poll, ControlFlow::WaitUntil));
        }
    }
}
