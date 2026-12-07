//! Suggest changes gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::gallery::{click_named, example, page_frame};
use crate::writing::{
    Decision, Segment, SuggestBlock, SuggestBlockKind, SuggestChangesProps, SuggestDecisions, SuggestStatus,
    SuggestedChange, suggest_changes,
};

fn t(s: &str) -> Segment {
    Segment::Text(s.to_owned())
}

fn ch(c: SuggestedChange) -> Segment {
    Segment::Change(c)
}

fn notice() -> Vec<SuggestBlock> {
    vec![
        SuggestBlock::new(
            "h",
            vec![
                t("Inspection photos "),
                ch(SuggestedChange::replace(
                    "c1",
                    "are going to be compressed",
                    "now upload faster",
                )),
            ],
        )
        .kind(SuggestBlockKind::Heading),
        SuggestBlock::new(
            "p1",
            vec![
                t("From 16 November, the app "),
                ch(SuggestedChange::replace(
                    "c2",
                    "will utilise on-device compression in order to",
                    "compresses photos on your device to",
                )
                .reason(Some("Plain words, present tense".into()))),
                t(" cut upload times on slow connections. In our beta, failed syncs fell from 4.1 % to 0.6 %"),
                ch(
                    SuggestedChange::delete("c3", ", which is a really significant improvement")
                        .reason(Some("Let the numbers speak".into())),
                ),
                t("."),
            ],
        ),
        SuggestBlock::new(
            "p2",
            vec![
                t("Photos are resized to 2,048 px on the long edge. "),
                ch(SuggestedChange::insert(
                    "c4",
                    "That is sharper than the app can display, so nothing you see changes. ",
                )),
                t("Your original stays on the device until the upload is confirmed"),
                ch(SuggestedChange::replace(
                    "c5",
                    " and then it gets deleted",
                    ", then it is removed",
                )),
                t("."),
            ],
        ),
        SuggestBlock::new(
            "p3",
            vec![
                t("If your sites need full resolution originals for audits, "),
                ch(SuggestedChange::replace(
                    "c6",
                    "please reach out to your account manager",
                    "turn on Keep originals in Settings, under Sync",
                )),
                t("."),
                ch(SuggestedChange::insert(
                    "c7",
                    " It applies to every inspector on your team.",
                )),
            ],
        ),
    ]
}

/// A customer notice with seven suggestions, all reviewed, loading, a clean draft, an error partway and view only.
pub fn render() -> Element {
    let title = "Customer notice: photo storage";
    let reviewed = notice()
        .iter()
        .flat_map(|b| b.segments.iter())
        .filter_map(|s| match s {
            Segment::Change(c) => Some(c.clone()),
            Segment::Text(_) => None,
        })
        .enumerate()
        .fold(SuggestDecisions::new(), |d, (n, c)| {
            d.with(&c, if n == 2 { Decision::Rejected } else { Decision::Accepted })
        });
    page_frame(
        "Suggest changes",
        "Track changes from the assistant, set inside the document.",
        [
            example(
                "Seven suggestions",
                suggest_changes(SuggestChangesProps::new(title, notice())),
            ),
            example(
                "Still suggesting",
                suggest_changes(
                    SuggestChangesProps::new(title, notice().into_iter().take(2).collect())
                        .status(SuggestStatus::Streaming)
                        .progress_label(Some("Reading paragraph 3 of 4".into())),
                ),
            ),
            example(
                "All reviewed",
                suggest_changes(SuggestChangesProps::new(title, notice())).default_decisions(reviewed),
            ),
            example(
                "Loading",
                suggest_changes(SuggestChangesProps::new(title, Vec::new()).status(SuggestStatus::Loading)),
            ),
            example(
                "A clean draft",
                suggest_changes(SuggestChangesProps::new(
                    title,
                    vec![SuggestBlock::new(
                        "p",
                        vec![t("Photos now upload faster on slow connections.")],
                    )],
                )),
            ),
            example(
                "Error partway",
                suggest_changes(
                    SuggestChangesProps::new(title, notice().into_iter().take(2).collect())
                        .status(SuggestStatus::Error)
                        .error(Some(
                            "The model stopped after paragraph 2. Retry to review the rest.".into(),
                        ))
                        .on_retry(|| {}),
                ),
            ),
            example(
                "View only",
                suggest_changes(SuggestChangesProps::new(title, notice()).disabled(true)),
            ),
        ],
    )
    .into_element()
}

/// Accept the first change, reject the next, undo, then accept all.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "suggest-changes-accept")?;
    s.frame("accepted")?;
    click_named(s, "suggest-changes-reject")?;
    s.frame("rejected")?;
    click_named(s, "suggest-changes-accept-all")?;
    s.frame("all")?;
    Ok(())
}
