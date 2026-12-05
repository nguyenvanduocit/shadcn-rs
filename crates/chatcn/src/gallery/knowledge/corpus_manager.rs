//! Corpus manager gallery.

use std::time::Duration;

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal};

use crate::gallery::{click_named, example, page_frame};
use crate::knowledge::{
    CorpusAccessLevel, CorpusCollection, CorpusGrant, CorpusGroup, CorpusIndexState, CorpusManagerProps, corpus_manager,
};

const NOW: Duration = Duration::from_secs(30 * 86_400);
const HOUR: u64 = 3_600;

fn groups() -> Vec<CorpusGroup> {
    vec![
        CorpusGroup::new("research", "Field research").members(Some(9)),
        CorpusGroup::new("planning", "Route planning").members(Some(14)),
        CorpusGroup::new("ops", "Night operations").members(Some(24)),
        CorpusGroup::new("support", "Customer support").members(Some(31)),
        CorpusGroup::new("legal", "Legal and privacy").members(Some(4)),
    ]
}

fn ago(secs: u64) -> Option<Duration> {
    Some(NOW.saturating_sub(Duration::from_secs(secs)))
}

fn collections() -> Vec<CorpusCollection> {
    vec![
        CorpusCollection::new("c1", "Night route research")
            .documents(1_284)
            .size(2_400_000_000)
            .description(Some("Interviews, readouts, surveys".into()))
            .indexed_at(ago(2 * HOUR))
            .access(vec![
                CorpusGrant::new("research", CorpusAccessLevel::Owner),
                CorpusGrant::new("planning", CorpusAccessLevel::Edit),
                CorpusGrant::new("ops", CorpusAccessLevel::View),
            ]),
        CorpusCollection::new("c2", "Ridership exports")
            .documents(412)
            .size(19_000_000_000)
            .description(Some("Monthly exports since 2023".into()))
            .state(CorpusIndexState::Indexing)
            .progress(Some(42))
            .indexed_at(ago(HOUR))
            .access(vec![CorpusGrant::new("planning", CorpusAccessLevel::Owner)]),
        CorpusCollection::new("c3", "Operations handbook")
            .documents(6_930)
            .size(1_100_000_000)
            .description(Some("Rotas, depot procedures".into()))
            .indexed_at(ago(11 * 24 * HOUR))
            .access(vec![
                CorpusGrant::new("ops", CorpusAccessLevel::Owner),
                CorpusGrant::new("support", CorpusAccessLevel::View),
            ]),
        CorpusCollection::new("c4", "Rider complaints")
            .documents(3_861)
            .size(640_000_000)
            .description(Some("Support tickets, call notes".into()))
            .state(CorpusIndexState::Failed)
            .error(Some(
                "The ticket export token ran out on 30 Oct. Reconnect the support desk source, then reindex.".into(),
            ))
            .access(vec![CorpusGrant::new("support", CorpusAccessLevel::Owner)]),
        CorpusCollection::new("c5", "Contracts and tenders")
            .documents(96)
            .size(310_000_000)
            .indexed_at(ago(24 * HOUR)),
    ]
}

/// Collections with reindex and editable access; read only; loading; empty.
pub fn render() -> Element {
    let list = Signal::new(collections());
    page_frame(
        "Corpus manager",
        "Reindex a stale collection, or change which groups can search one.",
        [
            example(
                "Reindex and access",
                corpus_manager(move || {
                    CorpusManagerProps::default()
                        .collections(list.get())
                        .groups(groups())
                        .now(Some(NOW))
                        .on_reindex(move |id| {
                            list.update(|l| {
                                for c in l.iter_mut().filter(|c| c.id == id) {
                                    c.state = CorpusIndexState::Indexing;
                                    c.progress = Some(0);
                                }
                            });
                        })
                        .on_access_change(move |id, access| {
                            list.update(|l| {
                                for c in l.iter_mut().filter(|c| c.id == id) {
                                    c.access = access.clone();
                                }
                            });
                        })
                })
                .default_editing(Some("c1".into())),
            ),
            example(
                "Read only, a private collection open",
                corpus_manager(
                    CorpusManagerProps::default()
                        .collections(collections().into_iter().skip(3).collect())
                        .groups(groups())
                        .now(Some(NOW)),
                )
                .default_editing(Some("c5".into())),
            ),
            example("Loading", corpus_manager(CorpusManagerProps::default().loading(true))),
            example("Empty", corpus_manager(CorpusManagerProps::default())),
        ],
    )
    .into_element()
}

/// Close the open list, open another, reindex.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "corpus-manager-access")?;
    s.frame("closed")?;
    click_named(s, "corpus-manager-reindex")?;
    s.frame("reindexing")?;
    Ok(())
}
