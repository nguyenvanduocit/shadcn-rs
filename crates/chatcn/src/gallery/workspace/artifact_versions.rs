//! Artifact versions: the menu switcher with its meta, and the compact stepper.

use std::time::{Duration, SystemTime};

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, clock, text_bound};

use super::{labelled, stack};
use crate::gallery::{example, page_frame};
use crate::workspace::{ArtifactVersion, ArtifactVersionsVariant, artifact_versions};

fn versions(now: SystemTime) -> Vec<ArtifactVersion> {
    let ago = |mins: u64| now.checked_sub(Duration::from_secs(mins.saturating_mul(60)));
    vec![
        ArtifactVersion::new("v1")
            .summary(Some("The count".to_owned()))
            .created_at(ago(52))
            .additions(Some(18))
            .deletions(Some(0)),
        ArtifactVersion::new("v2")
            .summary(Some("A progress bar".to_owned()))
            .created_at(ago(31))
            .additions(Some(9))
            .deletions(Some(2)),
        ArtifactVersion::new("v3")
            .summary(Some("The warning past 80%".to_owned()))
            .created_at(ago(12))
            .additions(Some(7))
            .deletions(Some(3)),
        ArtifactVersion::new("v4")
            .summary(Some("Copy and spacing".to_owned()))
            .created_at(ago(2))
            .additions(Some(4))
            .deletions(Some(4)),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let now = gui::clock::wall_time();
        let chosen = Signal::new("v4".to_owned());
        let list = Signal::new(versions(now));
        let menu = stack(12.0)
            .child(artifact_versions(move || list.get()).value(chosen).show_meta(true))
            .child(
                text_bound(move || format!("Showing {}", chosen.get()))
                    .text_size(12.0)
                    .opacity(0.6),
            );
        let _t = clock::after(Duration::from_millis(1_500), move || {
            list.update(|l| {
                l.push(
                    ArtifactVersion::new("v5")
                        .summary(Some("Dark theme".to_owned()))
                        .created_at(Some(gui::clock::wall_time()))
                        .additions(Some(3))
                        .deletions(Some(1)),
                );
            });
            chosen.set("v5".to_owned());
        });
        let compact = stack(16.0)
            .child(labelled(
                "Compact",
                artifact_versions(versions(now))
                    .variant(ArtifactVersionsVariant::Compact)
                    .default_value("v2"),
            ))
            .child(labelled(
                "The menu alone",
                artifact_versions(versions(now)).default_value("v3"),
            ))
            .child(labelled(
                "Disabled while writing",
                artifact_versions(versions(now)).disabled(true),
            ));
        page_frame(
            "Artifact versions",
            "Step through an artifact's versions: when each was written, what it changed, and a menu to jump to any.",
            [example("A fifth version arrives", menu), example("Variants", compact)],
        )
    })
    .into_element()
}

/// The newest, then one back.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.wait(Duration::from_millis(300));
    s.frame("four")?;
    s.wait(Duration::from_millis(1_500));
    s.frame("five")?;
    crate::gallery::click_named(s, "artifact-versions-previous")?;
    s.wait(Duration::from_millis(200));
    s.frame("back")?;
    Ok(())
}
