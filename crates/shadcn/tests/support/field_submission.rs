use gui::Scenario;
use std::time::Duration;

fn docs_root() -> impl Fn() -> gui::Element + Clone {
    let root = std::rc::Rc::<dyn Fn() -> gui::Element>::from(crate::docs::app());
    move || root()
}

#[derive(Debug)]
struct Submitted(String);

/// A clean report has no incident to reproduce. The isolated field fixture
/// faults only after the typed value reaches the real submit handler.
pub(super) fn field_submit_probe(name: &str) {
    if std::env::var_os("DOCS_FIELD_FIXTURE").is_some() {
        std::panic::panic_any(Submitted(name.to_owned()));
    }
}

#[test]
#[expect(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "test driver isolates the replay clock and reads the recorder's sealed disk output"
)]
fn field_replays_a_form_submission() {
    use gui::compositor::input_log::Event;
    use std::{fs, path::Path, process::Command, time::Instant};

    if std::env::var_os("DOCS_FIELD_FIXTURE").is_none() {
        let output = Command::new(std::env::current_exe().expect("test executable"))
            .args([
                "--exact",
                "field_submission::field_replays_a_form_submission",
                "--nocapture",
            ])
            .env("DOCS_FIELD_FIXTURE", "1")
            .output()
            .expect("isolated replay process");
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        return;
    }
    // The isolated child owns this hook. Signatures omit both the panic
    // payload and the source line, so observe them independently in each run.
    let (send, observed) = std::sync::mpsc::channel();
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Some(value) = info.payload().downcast_ref::<Submitted>()
            && let Some(at) = info.location()
        {
            // A hook can outlive the driver during process teardown.
            drop(send.send((value.0.clone(), format!("{}:{}", at.file(), at.line()))));
        }
        previous(info);
    }));
    let submit_location = |phase: &str| {
        let (value, location) = observed
            .try_recv()
            .unwrap_or_else(|_| panic!("{phase} did not reach the submit probe"));
        assert_eq!(value, "Ada", "{phase} submitted a different value");
        assert!(observed.try_recv().is_err(), "{phase} submitted twice");
        location
    };
    let size = (1440, 1600);
    let mut reference = Scenario::measuring(docs_root(), size.0, size.1, 1.0).expect("reference");
    reference.settle().expect("docs layout");
    let form = reference.locate("Form").expect("sidebar Form link");
    reference.click(form.0, form.1);
    reference.settle().expect("Form page");
    let profile = reference
        .locate("Member profile")
        .expect("Member profile in On this page");
    reference.click(profile.0, profile.1);
    reference.settle().expect("profile layout");
    let control = |name| {
        let frame = reference.last();
        let node = frame
            .walk()
            .find(|node| node.name == Some(name))
            .expect("worked form control");
        let bounds = gui::testing::window_bounds(frame, node);
        (bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0)
    };
    let name = control("name");
    let submit = control("submit");
    drop(reference);
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/docs-field-{}", std::process::id()));
    fs::create_dir(&dir).expect("new fixture directory");
    let config = gui::field::FieldConfig::new(&dir, gui::field::app!()).with_full_content();
    let mut app = gui::offscreen(
        docs_root,
        gui::RunOptions::default().field(Some(config)),
        size,
        1.0,
        Duration::from_millis(16),
    )
    .expect("offscreen recorder");
    let wait = |ready: &mut dyn FnMut() -> bool| {
        let start = Instant::now();
        while !ready() {
            assert!(start.elapsed() < Duration::from_secs(15), "field recording timed out");
            std::thread::sleep(Duration::from_millis(8));
        }
    };
    wait(&mut || app.presented().commit > 0);
    let click = |app: &mut gui::window::Offscreen, (x, y)| {
        app.send(Event::Moved(x, y));
        app.send(Event::Primary(true));
        app.send(Event::Primary(false));
    };
    click(&mut app, form);
    wait(&mut || {
        app.presented()
            .texts
            .iter()
            .any(|(_, text)| matches!(text.as_ref(), gui::compositor::ShownText::Field { multiline: true, .. }))
    });
    click(&mut app, profile);
    wait(&mut || app.presented().scroll.iter().any(|scroll| scroll.offset.1 > 0.0));
    // The controls are in the same presented layout. Deliver the edit and
    // submit in input order. The real handler observes which value arrived.
    click(&mut app, name);
    app.send(Event::Commit("Ada".to_owned()));
    click(&mut app, submit);
    let report = || {
        fs::read_dir(&dir).expect("reports").flatten().find_map(|entry| {
            fs::read_to_string(entry.path())
                .ok()
                .filter(|log| log.contains(" incident panic "))
        })
    };
    wait(&mut || report().is_some());
    drop(app);
    wait(&mut || report().is_some_and(|log| log.lines().last() == Some("end clean")));
    let log = report().expect("sealed report");
    let location = submit_location("recording");
    let (offset, incident) = log
        .lines()
        .enumerate()
        .find(|(_, line)| line.contains(" incident panic "))
        .expect("panic incident");
    assert!(
        incident.contains(&format!(" location \"{location}\"")),
        "unexpected panic: {incident}"
    );
    let signature =
        u64::from_str_radix(incident.split_whitespace().nth(3).expect("signature"), 16).expect("hex signature");
    let result = gui::field::replay(&log, docs_root);
    assert_eq!(
        result,
        gui::field::Replayed::Reproduced {
            signature,
            line: offset.checked_add(1).expect("log line")
        },
        "{log}"
    );
    assert_eq!(submit_location("replay"), location);
    fs::remove_dir_all(dir).expect("remove owned fixture");
}
