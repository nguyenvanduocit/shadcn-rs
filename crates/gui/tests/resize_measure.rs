//! Retained-work counts for a resizing virtual list and chart.

use std::time::Duration;

use gui::testing::{VirtualWindow, resize_workload, resize_workload_with};

#[derive(Debug)]
struct Step {
    placed: u64,
    m4_bytes: u64,
}

#[test]
#[ignore = "one million chart samples on a real GPU"]
fn resize_sync_measure() -> Result<(), String> {
    let baseline = measure("baseline", resize_workload)?;
    let short_list = measure("short_list", || resize_workload_with(1_000, 1_000_000))?;
    let long_chart = measure("long_chart", || resize_workload_with(1_000_000, 10_000_000))?;
    for (index, ((base, short), long)) in baseline.iter().zip(&short_list).zip(&long_chart).enumerate() {
        assert_eq!(
            base.placed, short.placed,
            "step {index}: placement depends on list length"
        );
        assert_eq!(
            base.m4_bytes, long.m4_bytes,
            "step {index}: M4 uploads depend on sample count"
        );
    }
    Ok(())
}

fn measure(case: &str, setup: fn() -> Box<dyn Fn() -> gui::Element>) -> Result<Vec<Step>, String> {
    // Match the list's bootstrap viewport. This measures width resizes
    // after warm-up with the normal one-viewport overscan.
    let initial = (320, 600);
    let timeout = Duration::from_secs(10);
    let mut window = VirtualWindow::start(setup, initial, 1.0, Duration::from_nanos(16_666_667))?;
    window.wait_exact(initial, timeout).ok_or("warm frame")?;
    let warm = window.take_chart_uploads();
    assert!(
        warm.resident > 0 && warm.m4 > 0,
        "warming the chart must exercise both probes: {warm:?}"
    );
    eprintln!("{case} warm chart: {warm:?}");
    window.take_presents();
    assert!(window.take_reports().iter().any(|r| r.list_rows > 0), "warm list probe");
    let mut steps = Vec::new();
    for step in 1..=64_u32 {
        let size = (initial.0.saturating_add(step), initial.1);
        let at = gui::clock::current_time();
        let joined = window.resize(size, 1.0);
        let waited = gui::clock::current_time().saturating_sub(at);
        window
            .wait_exact(size, timeout)
            .ok_or_else(|| format!("{case} step {step}: matching frame timed out"))?;
        let presents = window.take_presents();
        let reports = window.take_reports();
        let chart = window.take_chart_uploads();
        assert_eq!(chart.resident, 0, "{case} step {step}: resident samples uploaded again");
        let setups = reports.iter().map(|r| r.frame.setups.len()).sum::<usize>();
        let unmounts = reports.iter().map(|r| r.structure.unmounts).sum::<u64>();
        let bindings = reports.iter().map(|r| r.frame.bindings).sum::<u64>();
        let layout = reports.iter().map(|r| r.frame.visits.placed).sum::<u64>();
        let rows = reports.iter().map(|r| r.list_rows).sum::<u64>();
        // The list stays at the leading edge, with the default overscan of
        // one viewport. Its window includes the row at the trailing boundary.
        let row_budget = u64::from(size.1.saturating_mul(2).div_ceil(20).saturating_add(1));
        assert!(
            rows <= row_budget,
            "{case} step {step}: {rows} row layouts, budget {row_budget}"
        );
        assert_eq!((setups, unmounts, bindings), (0, 0, 0), "step {step}");
        assert!(
            presents.iter().all(|p| p.texture == size && p.window == size),
            "{presents:?}"
        );
        let exact = presents.iter().filter(|present| !present.fallback).count();
        assert_eq!(exact, 1, "step {step}: {presents:?}");
        if joined.is_some() {
            assert_eq!(presents.len(), 1, "step {step}: {presents:?}");
        }
        let m4_bytes = chart.m4;
        println!(
            "RESIZE-MEASURE {case}_step_{step}: setups {setups} unmounts {unmounts} bindings {bindings} rows {rows} placed {layout} presents {exact} resident_bytes {} bytes {m4_bytes}",
            chart.resident
        );
        eprintln!("{case} step {step}: wait {waited:?}, joined {joined:?}");
        steps.push(Step {
            placed: layout,
            m4_bytes,
        });
    }
    Ok(steps)
}
