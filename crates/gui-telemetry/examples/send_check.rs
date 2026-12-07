//! Runs a short session with recorded input in an offscreen window, to check that it reaches Datadog. With
//! `GUI_TELEMETRY_CLIENT_TOKEN` and `GUI_TELEMETRY_RUM_APPLICATION` set, run
//! `cargo run -p gui-telemetry --example send_check`, then open RUM sessions of `service:gui-telemetry-check`.
//! Without a token it prints `NoToken` and sends nothing.

use std::io::Write as _;
use std::time::Duration;

use gui::window::Input;
use gui::{Color, IntoElement, Styled};
use gui_telemetry::{Config, State, Telemetry};

/// musl's allocator serialises every thread on one lock
/// (<https://nickb.dev/blog/default-musl-allocator-considered-harmful-to-performance/>).
#[cfg(target_env = "musl")]
#[global_allocator]
static HEAP: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn screen() -> impl FnOnce() -> gui::Element + Clone + 'static {
    let name = gui::TextField::new("");
    let secret = gui::TextField::new("");
    move || {
        let field = |label: &'static str| {
            gui::div()
                .width(360.)
                .height(24.)
                .child(gui::text(label).text_color(Color::hex(0x1a1a1a)))
        };
        gui::div()
            .width(400.)
            .height(300.)
            .padding(20.)
            .background(Color::hex(0xf4f4f5))
            .child(field("Telemetry check"))
            .child(field("Name"))
            .child(
                gui::text_input(&name)
                    .width(360.)
                    .height(36.)
                    .background(Color::hex(0xffffff))
                    .text_color(Color::hex(0x1a1a1a)),
            )
            .child(field("Password"))
            .child(
                gui::text_input(&secret)
                    .input_type(gui::InputType::Password)
                    .width(360.)
                    .height(36.)
                    .background(Color::hex(0xffffff))
                    .text_color(Color::hex(0x1a1a1a)),
            )
            .child(
                gui::div()
                    .width(120.)
                    .height(40.)
                    .background(Color::hex(0x2563eb))
                    .radius(8.)
                    .on_click(|_| {})
                    .child(gui::text("Save changes").text_color(Color::hex(0xffffff))),
            )
            .into_element()
    }
}

fn main() -> std::io::Result<()> {
    let app = gui::field::App::new("gui-telemetry-check", env!("CARGO_PKG_VERSION"));
    let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/gui-telemetry-check");
    let telemetry = Telemetry::start(Config::new(app, directory).enabled(true).record_input(true));
    let state = telemetry.state();
    let session = telemetry.session().to_owned();
    if state == State::Active {
        telemetry.event("send check", &[]);
        let options = telemetry.attach(gui::RunOptions::default());
        let mut window = gui::offscreen(screen, options, (400, 300), 1., Duration::from_millis(16))
            .map_err(std::io::Error::other)?;
        let wait = |millis| std::thread::sleep(Duration::from_millis(millis));
        wait(1500);
        // Rest on the title, drag across it, then click each field and type, and click the button.
        window.input(Input::PointerMoved { x: 40., y: 30. });
        wait(800);
        window.input(Input::MouseDown { x: 40., y: 30. });
        window.input(Input::PointerMoved { x: 200., y: 30. });
        window.input(Input::MouseUp { x: 200., y: 30. });
        wait(400);
        for (x, y, typed) in [(60., 85., "Ada Lovelace"), (60., 145., "secret"), (70., 183., "")] {
            window.input(Input::MouseDown { x, y });
            window.input(Input::MouseUp { x, y });
            wait(400);
            for c in typed.chars() {
                window.input(Input::Key(gui::KeyEvent::for_test(
                    gui::Key::Character(c.to_string().into()),
                    Some(c.to_string()),
                    gui::Modifiers::default(),
                )));
                wait(150);
            }
            wait(1500);
        }
        wait(3000);
        drop(window);
    }
    // Dropping sends what is left.
    drop(telemetry);
    writeln!(std::io::stdout(), "{state:?} session {session}")
}
