//! Acceptance through the same view as the native field window.
#![expect(clippy::unwrap_used, reason = "a failed step fails acceptance")]

#[path = "support/field_defects.rs"]
mod defects;

#[path = "support/intake.rs"]
pub mod local;
mod support;

use std::path::PathBuf;
use std::sync::Arc;

#[test]
fn field_defects_fire_at_their_frames() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("accept-{}", std::process::id()));
    std::fs::create_dir(&root).expect("own a fresh capture directory");
    let result = std::panic::catch_unwind(|| investigate(&root));
    std::fs::remove_dir_all(&root).expect("remove this run's capture");
    if let Err(error) = result {
        std::panic::resume_unwind(error);
    }
    assert!(!root.exists(), "investigator left its capture directory");
}

fn investigate(root: &std::path::Path) {
    let intake = local::Intake::start(&[]);
    let config = gui_telemetry::Config::new(gui::field::App::new("field-obs-check", "1"), root)
        .endpoint(&intake.url)
        .client_token("local-test")
        .rum_application("");
    let telemetry = gui_telemetry::Telemetry::start(config.clone());
    let options = telemetry.attach(gui::RunOptions::default());
    options.profile.clone().unwrap().attach();
    let redraw = Arc::new(defects::Redraw::default());
    let mounted = Arc::clone(&redraw);
    // The native decoration root mounts the app under its named content component.
    let mut s = gui::Scenario::measuring(
        move || gui::once::component(move || defects::view(mounted)).named("content"),
        500,
        640,
        1.0,
    )
    .unwrap();
    s.settle().unwrap();
    let idle = s.frame("all off").unwrap();
    assert_eq!(idle.record.encode()[256], 0);
    println!(
        "FIELD-ACCEPT-MEASURE steady: setups {} bindings {} shapes {} records {}",
        idle.setups.len(),
        idle.bindings,
        idle.shaped,
        idle.paint.recorded
    );
    s.click_text("Remount details").unwrap();
    let report = s.frame("return key").unwrap();
    assert_eq!(report.record.encode()[256] & 4, 4);
    s.click_text("Steady redraw").unwrap();
    s.frame("arm injection").unwrap();
    s.act("engine fault", || redraw.after_frame());
    let report = s.frame("steady redraw").unwrap();
    assert_eq!(report.record.encode()[256] & 1, 1);
    let mut bits = 0;
    for _ in 0..5 {
        s.click_text("Progress tick").unwrap();
        bits |= s.frame("progress").unwrap().record.encode()[256];
    }
    assert_eq!(bits & 32, 32);
    s.click_text("Reshape on scroll").unwrap();
    s.frame("enabled").unwrap();
    s.hover(50.0, 210.0);
    s.frame("hover").unwrap();
    for _ in 0..8 {
        assert!(s.wheel(18.0));
        let report = s.frame("scroll").unwrap();
        assert_eq!(report.record.cause_bits(), 8, "the compositor scroll is the sole cause");
        bits |= report.record.encode()[256];
    }
    assert_eq!(bits & 2, 2);
    let session = telemetry.session().to_owned();
    gui::profile::pool().0.attach();
    drop(s);
    drop(options);
    drop(telemetry);
    support::replay(config);
    let cache = root.join("intake");
    std::fs::create_dir_all(&cache).unwrap();
    for (n, request) in intake
        .requests()
        .iter()
        .filter(|r| r.is_logs() && r.accepted())
        .enumerate()
    {
        std::fs::write(cache.join(format!("{n}.deflate")), &request.wire).unwrap();
        std::fs::write(cache.join(format!("{n}-logs.json")), &request.body).unwrap();
    }
    eprintln!("accepted session {session} in {}", cache.display());
    let referee = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/support/field_referee.py");
    for broken in [false, true] {
        let mut command = std::process::Command::new("python3");
        command.arg(&referee).arg(&cache).arg(&session).arg(root);
        if broken {
            command.arg("--broken");
        }
        let result = command.output().unwrap();
        let error = String::from_utf8_lossy(&result.stderr);
        assert_eq!(result.status.success(), !broken, "{error}");
        if broken {
            assert!(error.contains("detector frames"), "{error}");
        } else {
            eprintln!("{}", String::from_utf8_lossy(&result.stdout));
        }
    }
}
