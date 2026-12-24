//! Commenting on a live window (`gui::devtools`, `comments`): input sent as
//! the platform sends it, read back as an agent reads it.

use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use gui::app::RunOptions;
use gui::compositor::input_log::Event;
use gui::devtools::{ANSWER_WITHIN, Comment, Local};
use gui::edit::Preedit;
use gui::element::text;
use gui::image::Pixels;
use gui::prelude::*;
use gui::window::Offscreen;
use gui::{Color, Key, Modifiers, NamedKey, div};

fn press(w: &mut Offscreen, key: NamedKey, modifiers: Modifiers) {
    w.send(Event::Modifiers(modifiers));
    w.send(Event::Key {
        key: Key::Named(key),
        text: None,
        repeat: false,
    });
    w.send(Event::KeyUp { key: Key::Named(key) });
    w.send(Event::Modifiers(Modifiers::default()));
}

fn type_in(w: &mut Offscreen, typed: &str) {
    for c in typed.chars() {
        let c = c.to_string();
        w.send(Event::Key {
            key: Key::Character(c.as_str().into()),
            text: Some(c),
            repeat: false,
        });
    }
}

fn click(w: &mut Offscreen, x: f32, y: f32) {
    w.send(Event::Moved(x, y));
    w.send(Event::Primary(true));
    w.send(Event::Primary(false));
}

#[test]
fn a_person_points_at_a_node_and_an_agent_reads_what_they_said_of_it() {
    let (clicked, keyed) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let (clicks, keys) = (Arc::clone(&clicked), Arc::clone(&keyed));
    let local = Local::new();
    let told = Arc::new(Mutex::new(Vec::new()));
    let (handle, tells) = (local.clone(), Arc::clone(&told));
    let mut w = gui::offscreen(
        move || {
            handle.on_comment(gui::mailbox(move |c: Comment| {
                tells.lock().expect("no panic held it").push(c);
            }));
            move || {
                div()
                    .size(pct(100.0))
                    .background(Color::WHITE)
                    .on_key_down(move |_| {
                        keys.fetch_add(1, SeqCst);
                        false
                    })
                    .child(
                        div()
                            .named("save")
                            .width(120.0)
                            .height(40.0)
                            .background(Color::hex(0x00dd_dddd))
                            .on_click(move |_| {
                                clicks.fetch_add(1, SeqCst);
                            })
                            .child(text("Save")),
                    )
                    .into_element()
            }
        },
        RunOptions::default().devtools(local.clone()),
        (480, 240),
        1.0,
        Duration::from_millis(16),
    )
    .expect("an offscreen window");
    let until = Instant::now() + Duration::from_secs(5);
    while w.presented().frame == 0 {
        assert!(Instant::now() < until, "a first frame");
        thread::sleep(Duration::from_millis(2));
    }
    let ask = |line: &str| local.ask(line).recv_timeout(ANSWER_WITHIN).expect("an answer");
    let shift = Modifiers::default().shift(true);

    // The app has the keys until the comments are on, and none after.
    click(&mut w, 300.0, 200.0);
    type_in(&mut w, "a");
    assert!(ask("comments").starts_with("no comment after 0"));
    let before = keyed.load(SeqCst);

    press(&mut w, NamedKey::F12, shift);
    click(&mut w, 10.0, 10.0);
    type_in(&mut w, "too tightx");
    press(&mut w, NamedKey::Backspace, Modifiers::default());
    type_in(&mut w, ", ");
    w.send(Event::Preedit(Preedit::default().text("đêm".to_owned())));
    w.send(Event::Commit("đệm".to_owned()));
    ask("focus");
    assert!(ask("comments").starts_with("no comment after 0"), "not sent yet");
    press(&mut w, NamedKey::Enter, Modifiers::default());

    let said = ask("comments");
    assert!(said.starts_with("comment 1: too tight, đệm\n"), "{said}");
    assert!(said.contains("Text \"Save\""), "the text pointed at: {said}");
    assert!(
        said.contains("in @") && said.contains(" save: "),
        "what it sits in: {said}"
    );
    assert!(said.contains("what takes a click there: @0/0/0/0 save"), "{said}");
    assert!(ask("comments --after=1").starts_with("no comment after 1 (1 sent"));
    let path = said
        .split_once("screenshot ")
        .and_then(|(_, rest)| rest.split_once(" (the node"))
        .map(|(path, _)| path)
        .expect("a screenshot");
    ask("focus");
    let heard = told.lock().expect("no panic held it").clone();
    let [one] = heard.as_slice() else {
        panic!("the app is told of it once: {heard:?}");
    };
    assert_eq!((one.number, one.text.as_str()), (1, "too tight, đệm"));
    assert_eq!(one.screenshot.as_deref(), Some(std::path::Path::new(path)));
    assert_eq!(one.to_string(), said);
    let picture = Pixels::load_png(path).expect("the screenshot");
    assert_eq!((picture.width(), picture.height()), (480, 240));
    let outlined = |p: &Pixels| p.data().chunks(4).any(|c| c == [0xf9, 0x73, 0x16, 0xff]);
    assert!(outlined(&picture), "the node is outlined in it");
    let boxed = |p: &Pixels| p.data().chunks(4).any(|c| c == [0x11, 0x11, 0x1b, 0xff]);
    assert!(!boxed(&picture), "the box typed in is not in it");
    assert_eq!(
        (clicked.load(SeqCst), keyed.load(SeqCst)),
        (0, before),
        "the app got none of it"
    );

    // Esc drops the comment being typed, then ends; the app has its input back.
    click(&mut w, 10.0, 10.0);
    type_in(&mut w, "never mind");
    press(&mut w, NamedKey::Escape, Modifiers::default());
    press(&mut w, NamedKey::Escape, Modifiers::default());
    assert!(ask("comments --after=1").starts_with("no comment after 1 (1 sent"));
    click(&mut w, 10.0, 10.0);
    type_in(&mut w, "b");
    ask("focus");
    assert_eq!(clicked.load(SeqCst), 1);
    let dir = std::path::Path::new(path).parent().expect("their directory");
    std::fs::remove_dir_all(dir).expect("cleaned up");
}
