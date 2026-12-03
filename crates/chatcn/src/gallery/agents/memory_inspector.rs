//! Memory inspector: four memories with source, author and use, filtered by scope, deletes waiting out an undo;
//! then nothing remembered yet, and read only.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal};

use crate::agents::{InspectedMemory, MemoryInspectorProps, MemoryScope, MemorySource, memory_inspector};
use crate::gallery::agents::samples::stack;
use crate::gallery::{click_named, example, page_frame};

const DAY: u64 = 86_400;
/// The page's "now": forty days in, so every sample sits in the past.
const NOW: Duration = Duration::from_secs(40 * DAY);

fn ago(secs: u64) -> Duration {
    NOW.saturating_sub(Duration::from_secs(secs))
}

fn memories() -> Vec<InspectedMemory> {
    vec![
        InspectedMemory::new("m1", "Prefers answers with the SQL first, then the explanation.")
            .source_detail(Some("Revenue by region, Q3".to_owned()))
            .created_by("Assistant".to_owned())
            .created_at(ago(6 * DAY))
            .last_used_at(Some(ago(2 * 3_600)))
            .uses(31),
        InspectedMemory::new(
            "m2",
            "The analytics replica lags production by about 4 minutes; never use it for refunds.",
        )
        .source(MemorySource::Tool)
        .source_detail(Some("query_postgres".to_owned()))
        .created_by("Checkout fix".to_owned())
        .created_at(ago(2 * DAY))
        .last_used_at(Some(ago(20 * 60)))
        .uses(9)
        .scope(MemoryScope::Project),
        InspectedMemory::new("m3", "Release notes go out on Thursdays at 16:00 Berlin time.")
            .source(MemorySource::Manual)
            .source_detail(Some("Ines Moreau".to_owned()))
            .created_by("Ines Moreau".to_owned())
            .created_at(ago(21 * DAY))
            .last_used_at(Some(ago(5 * DAY)))
            .uses(4)
            .scope(MemoryScope::Project),
        InspectedMemory::new("m4", "Company fiscal year starts in February.")
            .source(MemorySource::Manual)
            .created_by("Tomas Lind".to_owned())
            .created_at(ago(40 * DAY))
            .scope(MemoryScope::Global),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let list = Signal::new(memories());
        let live = stack(768.0, 0.0).child(memory_inspector(move || {
            MemoryInspectorProps::new(list.get())
                .now(Some(NOW))
                .on_delete(move |id| list.update(|v| v.retain(|m| m.id != id)))
        }));
        let states = stack(768.0, 24.0)
            .child(memory_inspector(MemoryInspectorProps::new(Vec::new())))
            .child(memory_inspector(
                MemoryInspectorProps::new(memories().into_iter().take(2).collect()).now(Some(NOW)),
            ));
        page_frame(
            "Memory inspector",
            "The developer view of agent memory: source, author, last use and use count per entry, with undoable \
             deletes.",
            [example("Memory inspector", live), example("States", states)],
        )
    })
    .into_element()
}

/// A delete waits out its undo.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "memory-inspector-delete")?;
    s.frame("undo")?;
    s.wait(Duration::from_secs(6));
    s.frame("deleted")?;
    Ok(())
}
