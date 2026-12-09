//! Retained-work counts on the same workload as the native resize check.

use std::time::Duration;

use gui::testing::{VirtualWindow, resize_workload};

#[test]
#[ignore = "one million chart samples on a real GPU"]
fn resize_sync_measure() {
    let initial = (320, 240);
    let timeout = Duration::from_secs(10);
    let mut window = VirtualWindow::start(resize_workload, initial, 1.0, Duration::from_nanos(16_666_667))
        .expect("scripted display");
    window.wait_exact(initial, timeout).expect("warm frame");
    window.take_presents();
    window.take_reports();
    for step in 1..=64_u32 {
        let size = (initial.0.saturating_add(step), initial.1);
        let at = gui::clock::current_time();
        let joined = window.resize(size, 1.0);
        let waited = gui::clock::current_time().saturating_sub(at);
        window.wait_exact(size, timeout).expect("matching frame");
        let presents = window.take_presents();
        let reports = window.take_reports();
        let setups = reports.iter().map(|r| r.frame.setups.len()).sum::<usize>();
        let unmounts = reports.iter().map(|r| r.structure.unmounts).sum::<u64>();
        let bindings = reports.iter().map(|r| r.frame.bindings).sum::<u64>();
        let layout = reports.iter().map(|r| r.frame.visits.placed).sum::<u64>();
        assert_eq!((setups, unmounts, bindings), (0, 0, 0), "step {step}");
        assert!(layout <= 64, "step {step}: layout wrote {layout} nodes");
        assert!(
            presents.iter().all(|p| p.texture == size && p.window == size),
            "{presents:?}"
        );
        let exact = presents.iter().filter(|present| !present.fallback).count();
        assert_eq!(exact, 1, "step {step}: {presents:?}");
        if joined.is_some() {
            assert_eq!(presents.len(), 1, "step {step}: {presents:?}");
        }
        println!(
            "RESIZE-MEASURE step_{step}: setups {setups} unmounts {unmounts} bindings {bindings} placed {layout} presents {exact}"
        );
        eprintln!("step {step}: wait {waited:?}, joined {joined:?}");
    }
}
