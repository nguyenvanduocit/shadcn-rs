//! Artifact card inline: a clinic's reminder component gets its third version, and every state.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Div, Element, Scenario, ScenarioError, Signal, clock, div};

use super::stack;
use crate::conversation::{InlineArtifactVersion, artifact_card_inline};
use crate::gallery::{example, page_frame};
use crate::workspace::{ArtifactKind, ArtifactStatus};

/// The first version.
pub const V1: &str = "export function AppointmentReminder({ visit }) {
  return (
    <Card>
      <h3>{visit.patient}</h3>
      <p>{visit.time}</p>
      <p>{visit.doctor}</p>
      <p>{visit.address}</p>
      <Button>Confirm</Button>
    </Card>
  );
}";

/// The second: a time zone and a reschedule link.
pub const V2: &str = "export function AppointmentReminder({ visit }) {
  return (
    <Card>
      <h3>{visit.patient}</h3>
      <p>{format(visit.time, visit.zone)}</p>
      <p>{visit.doctor}</p>
      <p>{visit.address}</p>
      <Button>Confirm</Button>
      <a href={visit.reschedule}>Reschedule</a>
    </Card>
  );
}";

/// The third: the late change notice, Confirm wired, the address in its own part.
pub const V3: &str = "export function AppointmentReminder({ visit, onConfirm }) {
  const late = hoursUntil(visit.time) < 24;
  return (
    <Card>
      <h3>{visit.patient}</h3>
      <p>{format(visit.time, visit.zone)}</p>
      {late && <Notice>Changes now need a call</Notice>}
      <p>{visit.doctor}</p>
      <Address place={visit.place} />
      <Button onClick={onConfirm}>Confirm</Button>
      <a href={visit.reschedule}>Reschedule</a>
    </Card>
  );
}";

const PLAN: &str = "# Spring menu launch\n\nWeek 1: tasting with the floor team\nWeek 2: photos and copy\n\nWeek 3: \
                    soft launch at lunch\nWeek 4: full launch\n\nOwner: Rita";

fn versions(n: usize) -> Vec<InlineArtifactVersion> {
    [V1, V2, V3]
        .iter()
        .take(n)
        .zip(1_usize..)
        .map(|(v, i)| InlineArtifactVersion::new(format!("v{i}"), *v))
        .collect()
}

/// A label over its example.
fn labelled(label: &'static str, body: impl IntoElement) -> Div {
    stack(8.0)
        .min_width(0.0)
        .child(div().text_size(12.0).font_weight(500).opacity(0.6).child(label))
        .child(body)
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        // The demo: the third version is written line by line, then the card follows it.
        let list = Signal::new(versions(2));
        let status = Signal::new(ArtifactStatus::Done);
        let open = Signal::new(false);
        let lines: Vec<&'static str> = V3.lines().collect();
        let total = lines.len();
        let tick = move |n: usize| {
            let text = lines.iter().take(n).copied().collect::<Vec<_>>().join("\n");
            list.update(|l| {
                if let Some(last) = l.get_mut(2) {
                    last.content = Some(text);
                } else {
                    l.push(InlineArtifactVersion::new("v3", text));
                }
            });
        };
        for (n, ms) in (1..=total).zip((720_u64..).step_by(120)) {
            let tick = tick.clone();
            let _t = clock::after(Duration::from_millis(ms), move || {
                if n == 1 {
                    status.set(ArtifactStatus::Streaming);
                }
                tick(n);
                if n == total {
                    status.set(ArtifactStatus::Done);
                }
            });
        }
        let demo = stack(12.0)
            .width(560.0)
            .child(div().text_size(14.0).child(gui::text(
                "Version three adds the late change notice and wires Confirm to your handler. The address moved \
                 into its own component so the map link can live there.",
            )))
            .child(
                artifact_card_inline("AppointmentReminder.tsx".to_owned(), move || list.get())
                    .label("React component".to_owned())
                    .status(move || status.get())
                    .open(move || open.get())
                    .on_open(move |_| open.update(|o| *o = !*o)),
            );
        let card = |n: usize| artifact_card_inline("AppointmentReminder.tsx".to_owned(), versions(n));
        let states = div()
            .display(Display::Grid)
            .grid_columns(vec![gui::Track::Fr(1.0), gui::Track::Fr(1.0)])
            .column_gap(40.0)
            .row_gap(32.0)
            .width(pct(100.0))
            .child(labelled(
                "Writing",
                artifact_card_inline(
                    "AppointmentReminder.tsx".to_owned(),
                    vec![InlineArtifactVersion::new(
                        "v1",
                        V1.lines().take(7).collect::<Vec<_>>().join("\n"),
                    )],
                )
                .status(ArtifactStatus::Streaming)
                .on_open(|_| {}),
            ))
            .child(labelled(
                "One version",
                card(1).label("React component".to_owned()).on_open(|_| {}),
            ))
            .child(labelled(
                "Second of three, with its changes",
                card(3)
                    .label("React component".to_owned())
                    .default_version(1)
                    .on_open(|_| {}),
            ))
            .child(labelled(
                "Open in the panel",
                card(3).label("React component".to_owned()).open(true).on_open(|_| {}),
            ))
            .child(labelled(
                "Stopped before it finished",
                card(1).status(ArtifactStatus::Error).on_retry(|| {}),
            ))
            .child(labelled(
                "A document with a long title",
                artifact_card_inline(
                    "Spring menu launch plan for the Matosinhos and Porto kitchens".to_owned(),
                    vec![InlineArtifactVersion::new("v1", PLAN)],
                )
                .kind(ArtifactKind::Document),
            ))
            .child(labelled("Disabled", card(3).disabled(true)));
        page_frame(
            "Artifact card inline",
            "An artifact inside a message that keeps every version; step back and the minimap marks the lines that \
             version added.",
            [example("A third version", demo), example("States", states)],
        )
    })
    .into_element()
}

/// The third version written, then a step back to the second.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.wait(Duration::from_millis(1_200));
    s.frame("writing")?;
    s.wait(Duration::from_secs(2));
    s.frame("third")?;
    crate::gallery::click_named(s, "artifact-card-inline-previous")?;
    s.wait(Duration::from_millis(200));
    s.frame("second")?;
    Ok(())
}
