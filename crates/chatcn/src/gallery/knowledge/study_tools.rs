//! Study tools gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::gallery::{click_named, example, page_frame};
use crate::knowledge::{
    Flashcard, GuidePoint, GuideSection, QuizQuestion, StudySource, StudyStatus, StudyTab, StudyToolsProps, study_tools,
};

fn sources() -> Vec<StudySource> {
    vec![
        StudySource::new("survey", "Commuter survey, spring wave"),
        StudySource::new("counts", "Platform counts, March to June"),
        StudySource::new("notes", "Workshop notes with station staff"),
    ]
}

fn material() -> StudyToolsProps {
    StudyToolsProps::default()
        .sources(sources())
        .flashcards(vec![
            Flashcard::new(
                "peak",
                "When did morning platform crowding peak after the schedule change?",
                "Between 08:10 and 08:30, about twenty minutes later than before.",
            )
            .source(Some("counts".into())),
            Flashcard::new(
                "bike",
                "What share of surveyed riders arrive by bike?",
                "Roughly one in eight.",
            )
            .source(Some("survey".into())),
            Flashcard::new(
                "lifts",
                "Which complaint did station staff hear most often?",
                "Lifts out of service at the two transfer stations.",
            )
            .source(Some("notes".into())),
        ])
        .quiz(vec![
            QuizQuestion::new(
                "q1",
                "What moved the morning peak later?",
                vec![
                    "A fare increase".into(),
                    "The first express train leaving twenty minutes later".into(),
                    "A closed entrance".into(),
                    "School holidays".into(),
                ],
                1,
            )
            .explanation("The counts shift by the same twenty minutes as the new timetable.".into())
            .source(Some("counts".into())),
        ])
        .guide(vec![
            GuideSection::new(
                "what",
                "What changed",
                vec![
                    GuidePoint::new(
                        "The morning peak moved about twenty minutes later.",
                        vec!["counts".into()],
                    ),
                    GuidePoint::new("Crowding at the peak rose by a quarter.", vec!["counts".into()]),
                ],
            ),
            GuideSection::new(
                "why",
                "Why riders noticed",
                vec![GuidePoint::new(
                    "Lift outages made transfers slower at the busiest stations.",
                    vec!["notes".into(), "survey".into()],
                )],
            ),
        ])
}

/// Flip a card, grade it, then try the quiz and the guide.
pub fn render() -> Element {
    page_frame(
        "Study tools",
        "Flashcards, a quiz and a study guide made from the selected sources.",
        [
            example("Flashcards", study_tools(material())),
            example("Study guide", study_tools(material()).default_tab(StudyTab::Guide)),
            example("Generating", study_tools(material().status(StudyStatus::Generating))),
            example(
                "Error",
                study_tools(material().status(StudyStatus::Error).error(Some(
                    "Two sources are still being read. Generate again once they finish.".into(),
                )))
                .on_retry(|| {}),
            ),
            example("No sources selected", study_tools(StudyToolsProps::default())),
        ],
    )
    .into_element()
}

/// Flip the first card and grade it.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "study-tools-card")?;
    s.wait(std::time::Duration::from_millis(300));
    s.frame("flipped")?;
    click_named(s, "study-tools-good")?;
    s.frame("graded")?;
    Ok(())
}
