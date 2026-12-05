//! Source sync grid gallery.

use std::time::Duration;

use gui::prelude::*;
use gui::{Element, Icon, Scenario, ScenarioError};

use crate::gallery::{click_named, example, page_frame};
use crate::knowledge::{SourceSyncGridProps, SyncSource, SyncState, source_sync_grid};

const NOW: Duration = Duration::from_secs(10 * 86_400);

fn sources() -> Vec<SyncSource> {
    vec![
        SyncSource::new("drive", "Team drive", "Shared drive")
            .icon(Some(Icon::FileText))
            .items(12_840)
            .last_sync_at(Some(NOW.saturating_sub(Duration::from_secs(12 * 60)))),
        SyncSource::new("wiki", "Engineering wiki", "Wiki")
            .icon(Some(Icon::BookOpen))
            .state(SyncState::Syncing)
            .items(3_204)
            .progress(Some(1_872)),
        SyncSource::new("tickets", "Support tickets", "Ticket tracker")
            .icon(Some(Icon::Inbox))
            .state(SyncState::Error)
            .items(48_115)
            .error(Some(
                "The access token ran out yesterday. Add a fresh token under Connections, then sync again.".into(),
            )),
        SyncSource::new("help", "Help center", "Website")
            .icon(Some(Icon::Globe))
            .state(SyncState::Paused)
            .items(412)
            .last_sync_at(Some(NOW.saturating_sub(Duration::from_secs(3 * 86_400)))),
        SyncSource::new("catalog", "Product catalog", "Database")
            .icon(Some(crate::icons::database()))
            .state(SyncState::Never),
    ]
}

/// Sources in every sync state, with Sync now; then read only.
pub fn render() -> Element {
    page_frame(
        "Source sync grid",
        "See which knowledge sources are current, which are syncing and which need a fix.",
        [
            example(
                "Synced, syncing, failed, paused and never synced",
                source_sync_grid(
                    SourceSyncGridProps::default()
                        .sources(sources())
                        .now(Some(NOW))
                        .on_resync(|_| {}),
                ),
            ),
            example(
                "Read only",
                source_sync_grid(
                    SourceSyncGridProps::default()
                        .sources(sources().into_iter().take(3).collect())
                        .now(Some(NOW)),
                ),
            ),
        ],
    )
    .into_element()
}

/// Ask for a sync.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "source-sync-resync")?;
    s.frame("asked")?;
    Ok(())
}
