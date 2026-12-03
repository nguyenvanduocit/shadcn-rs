//! Trace group: reads folding into one line with what is being read now, and a large group of 300 steps.

use std::time::Duration;

use gui::component::{each, once};
use gui::prelude::*;
use gui::{Element, Icon, Scenario, ScenarioError, Signal, div};

use crate::agents::{TraceGroupProps, TraceStatus, TraceStepProps, trace, trace_group, trace_step};
use crate::gallery::{example, page_frame};

const FILES: [&str; 8] = [
    "src/app/runs/layout.tsx",
    "src/app/runs/page.tsx",
    "src/app/runs/loading.tsx",
    "src/components/runs-header.tsx",
    "src/components/runs-sidebar.tsx",
    "src/lib/projects.ts",
    "src/lib/session.ts",
    "next.config.ts",
];

/// The page.
pub fn render() -> Element {
    once::component(|| {
        // One more file read every 400 ms; the group is done once all are read.
        let read = Signal::new(0_usize);
        for i in 1..=FILES.len() {
            let at = Duration::from_millis(400).saturating_mul(u32::try_from(i).unwrap_or(u32::MAX));
            let _t = gui::clock::after(at, move || read.set(i));
        }
        let live = div().width(560.0).child(
            trace()
                .child(trace_group(
                    TraceGroupProps::new(TraceStatus::Done, "Searched 4 sites")
                        .icon(Some(Icon::Search))
                        .duration(Some(Duration::from_millis(3_400))),
                    || {
                        Vec::from(["nextjs.org", "react.dev", "github.com", "vercel.com"].map(|d| {
                            trace_step(TraceStepProps::new(TraceStatus::Done, "Read").detail(Some(d.to_owned())))
                        }))
                    },
                ))
                .child(
                    trace_group(
                        move || {
                            let n = read.get();
                            let done = n >= FILES.len();
                            TraceGroupProps::new(
                                if done { TraceStatus::Done } else { TraceStatus::Running },
                                format!("Read {n} files"),
                            )
                            .active_title(Some(format!("Reading {} files", n.saturating_add(1))))
                            .current(FILES.get(n.min(FILES.len().saturating_sub(1))).map(|f| (*f).to_owned()))
                        },
                        move || {
                            vec![
                                each(
                                    move || (0..read.get()).collect::<Vec<usize>>(),
                                    |i| *i,
                                    |row| {
                                        let i = row.key();
                                        trace_step(
                                            TraceStepProps::new(TraceStatus::Done, "Read")
                                                .detail(FILES.get(i).map(|f| (*f).to_owned()))
                                                .icon(Some(Icon::FileText)),
                                        )
                                    },
                                )
                                .into_element(),
                            ]
                        },
                    )
                    .default_open(false),
                ),
        );
        let large = div().width(560.0).child(trace().child(trace_group(
            TraceGroupProps::new(TraceStatus::Done, "Checked 300 routes").duration(Some(Duration::from_secs(42))),
            || {
                (1..=300)
                    .map(|i| {
                        trace_step(
                            TraceStepProps::new(TraceStatus::Done, "Check")
                                .detail(Some(format!("/runs/{i}")))
                                .duration(Some(Duration::from_millis(140))),
                        )
                    })
                    .collect::<Vec<_>>()
            },
        )));
        page_frame(
            "Trace group",
            "Consecutive steps folded into one line, with what the agent is doing right now.",
            [example("Live group", live), example("300 steps", large)],
        )
    })
    .into_element()
}

/// The reads go by, the group finishes, and the large group opens.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("reading")?;
    s.wait(Duration::from_millis(3_600));
    s.frame("read 8 files")?;
    let groups: Vec<(f32, f32)> = s
        .last()
        .nodes
        .iter()
        .filter(|n| n.name == Some("trace-header"))
        .map(|n| {
            let b = n.bounds(gui::inspect::OUTSIDE);
            (b.x + b.width / 2.0, b.y + b.height / 2.0)
        })
        .collect();
    if let Some((x, y)) = groups.last() {
        s.click(*x, *y);
        s.settle()?;
    }
    s.frame("300 steps open")?;
    Ok(())
}
