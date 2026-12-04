//! Research progress: a live run through its phases, and every state.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use crate::gallery::{example, page_frame};
use crate::research::{
    ResearchActivity, ResearchActivityKind as K, ResearchCurrent, ResearchPhase, ResearchPlanStep,
    ResearchProgressProps, ResearchStatus, ResearchStepStatus as S, research_progress,
};

/// The question every example asks.
pub const QUESTION: &str = "How long should a line of text be on screen?";

/// The four-step plan with `done` steps done and the next one active.
#[must_use]
pub fn plan(done: usize) -> Vec<ResearchPlanStep> {
    [
        "Collect typographic guidance on line length",
        "Find controlled studies of reading on screen",
        "Compare speed, comprehension and preference",
        "Turn the findings into interface defaults",
    ]
    .iter()
    .enumerate()
    .map(|(i, t)| {
        let status = match i.cmp(&done) {
            std::cmp::Ordering::Less => S::Done,
            std::cmp::Ordering::Equal => S::Active,
            std::cmp::Ordering::Greater => S::Pending,
        };
        ResearchPlanStep::new(format!("step-{i}"), *t).status(status)
    })
    .collect()
}

/// One tick of the live run: its phase, plan, live line and log.
fn at(tick: u32) -> ResearchProgressProps {
    let searches = [
        "optimal line length characters per line",
        "line length preference online news study",
        "WCAG line length 80 characters",
    ];
    let reads = [
        "Readability: the optimal line length",
        "The effects of line length on reading online news",
        "Understanding success criterion 1.4.8",
    ];
    let (phase, done, current) = match tick {
        0 => (
            ResearchPhase::Planning,
            0,
            ResearchCurrent::new(K::Think, "Breaking the question into steps"),
        ),
        1..=3 => (
            ResearchPhase::Searching,
            1,
            ResearchCurrent::new(
                K::Search,
                searches.get(idx(tick.saturating_sub(1))).copied().unwrap_or_default(),
            ),
        ),
        4..=6 => (
            ResearchPhase::Reading,
            2,
            ResearchCurrent::new(
                K::Read,
                reads.get(idx(tick.saturating_sub(4))).copied().unwrap_or_default(),
            ),
        ),
        _ => (
            ResearchPhase::Writing,
            3,
            ResearchCurrent::new(K::Think, "Drafting the summary"),
        ),
    };
    let mut activity = Vec::new();
    for (i, q) in searches.iter().enumerate().take(idx(tick.saturating_sub(1).min(3))) {
        activity.push(ResearchActivity::new(format!("s{i}"), K::Search, *q));
    }
    for (i, r) in reads.iter().enumerate().take(idx(tick.saturating_sub(4).min(3))) {
        activity.push(ResearchActivity::new(format!("r{i}"), K::Read, *r));
    }
    ResearchProgressProps::new(QUESTION, ResearchStatus::Running)
        .phase(phase)
        .plan(plan(done))
        .current(Some(current))
        .activity(activity)
        .sources_read(Some(u64::from(tick.saturating_sub(3).saturating_mul(9))))
        .sources_found(Some(u64::from(tick.min(3).saturating_mul(32))))
}

/// A tick as an index.
fn idx(n: u32) -> usize {
    usize::try_from(n).unwrap_or(0)
}

fn states() -> gui::Div {
    let cards = [
        ResearchProgressProps::new(QUESTION, ResearchStatus::Queued)
            .plan(plan(4).into_iter().map(|s| s.status(S::Pending)).collect())
            .queued_note(Some("Queued, starts when a research slot frees up".to_owned()))
            .on_cancel(|| {}),
        ResearchProgressProps::new(QUESTION, ResearchStatus::Complete)
            .phase(ResearchPhase::Writing)
            .duration(Some(Duration::from_secs(401)))
            .sources_read(Some(64))
            .summary(Some(
                "Read 64 sources and cited 11. The report runs 1,180 words.".to_owned(),
            ))
            .on_open_report(|| {}),
        ResearchProgressProps::new(QUESTION, ResearchStatus::Cancelled)
            .phase(ResearchPhase::Reading)
            .plan(plan(1))
            .duration(Some(Duration::from_secs(124)))
            .sources_read(Some(21))
            .on_open_report(|| {}),
        ResearchProgressProps::new(QUESTION, ResearchStatus::Failed)
            .phase(ResearchPhase::Searching)
            .plan(plan(0))
            .duration(Some(Duration::from_secs(38)))
            .error(Some(
                "The search provider rejected 4 queries in a row (rate limited). Wait a minute, then retry, or lower \
                 the run's search budget in settings."
                    .to_owned(),
            ))
            .on_retry(|| {}),
    ];
    div()
        .display(Display::Flex)
        .flex_wrap(true)
        .gap(16.0)
        .align_items(Align::Start)
        .children(cards.map(|p| div().width(500.0).child(research_progress(p))))
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let tick = Signal::new(0_u32);
        let status = Signal::new(ResearchStatus::Running);
        for t in 1..=8_u32 {
            let _ = gui::clock::after(Duration::from_millis(u64::from(t) * 1_200), move || {
                if t == 8 {
                    status.set(ResearchStatus::Complete);
                } else {
                    tick.set(t);
                }
            });
        }
        let live = div().max_width(576.0).child(research_progress(move || {
            let s = status.get();
            let p = at(tick.get())
                .status(s)
                .on_cancel(move || status.set(ResearchStatus::Cancelled));
            if s == ResearchStatus::Complete {
                p.sources_read(Some(36))
                    .summary(Some(
                        "Read 36 sources and cited 9. The report runs 1,040 words.".to_owned(),
                    ))
                    .on_open_report(|| {})
            } else {
                p.on_open_report(|| {})
            }
        }));
        page_frame(
            "Research progress",
            "A deep research run from plan to report: phases, sources read, the page being read now, and Cancel.",
            [example("Research run", live), example("Every state", states())],
        )
    })
    .into_element()
}

/// The run plans, searches, reads, writes, and completes.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("planning")?;
    s.wait(Duration::from_millis(2_500));
    s.frame("searching")?;
    s.wait(Duration::from_millis(3_600));
    s.frame("reading")?;
    s.wait(Duration::from_millis(4_000));
    s.frame("complete")?;
    Ok(())
}
