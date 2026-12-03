//! Questionnaire: three clarifying questions before a CSV export (one choice, several with Other, free text) and a
//! summary before sending; then the read-only state once the answers are sent.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use crate::gallery::{click_named, example, page_frame};
use crate::runs::{Answer, Question, QuestionOption, QuestionnaireAnswers, QuestionnaireProps, questionnaire};

/// The CSV export questions.
#[must_use]
pub fn export_questions() -> Vec<Question> {
    vec![
        Question::single(
            "scope",
            "Which runs should the export include?",
            vec![
                QuestionOption::new("filtered", "Only the runs that match the current filters"),
                QuestionOption::new("page", "Only the visible page").description(Some("20 rows, instant".to_owned())),
                QuestionOption::new("all", "Every run in the project")
                    .description(Some("Streams the file in chunks".to_owned())),
            ],
        )
        .description(Some(
            "The runs table has 48,210 rows. Exporting all of them takes about 40 s.".to_owned(),
        )),
        Question::multi(
            "columns",
            "Which columns should it have?",
            vec![
                QuestionOption::new("status", "Status"),
                QuestionOption::new("duration", "Duration"),
                QuestionOption::new("cost", "Cost"),
                QuestionOption::new("model", "Model"),
            ],
        )
        .allow_other(true),
        Question::free_text("notes", "Anything else I should know?")
            .placeholder(Some("Date format, file name, who downloads it".to_owned())),
    ]
}

fn sign_in_questions() -> (Vec<Question>, QuestionnaireAnswers) {
    let questions = vec![
        Question::single(
            "auth",
            "How should users sign in?",
            vec![
                QuestionOption::new("both", "GitHub and Google"),
                QuestionOption::new("email", "Email link"),
            ],
        ),
        Question::multi(
            "roles",
            "Which roles do you need?",
            vec![
                QuestionOption::new("admin", "Admin"),
                QuestionOption::new("member", "Member"),
            ],
        )
        .allow_other(true),
        Question::free_text("notes", "Anything else?"),
    ];
    let mut answers = QuestionnaireAnswers::new();
    answers.insert("auth".to_owned(), Answer::Choice("both".to_owned()));
    answers.insert(
        "roles".to_owned(),
        Answer::Choices {
            picked: vec!["admin".to_owned(), "member".to_owned()],
            other: Some("Billing viewer".to_owned()),
        },
    );
    answers.insert("notes".to_owned(), Answer::Skipped);
    (questions, answers)
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let sent = Signal::new(false);
        let live = questionnaire(move || {
            QuestionnaireProps::new(export_questions())
                .title("A few questions before I add CSV export".to_owned())
                .submitted(sent.get())
        })
        .on_submit(move |_| sent.set(true))
        .on_dismiss(|| {});
        let (questions, answers) = sign_in_questions();
        let done = questionnaire(QuestionnaireProps::new(questions).submitted(true)).default_value(answers);
        page_frame(
            "Questionnaire",
            "Clarifying questions one at a time, with Skip, a stepper and a summary before sending.",
            [
                example("Clarifying questions", div().width(512.0).child(live)),
                example("Answered", div().width(512.0).child(done)),
            ],
        )
    })
    .into_element()
}

/// Pick the first choice and go on.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("first")?;
    click_named(s, "questionnaire-choice")?;
    s.frame("picked")?;
    click_named(s, "questionnaire-next")?;
    s.wait(std::time::Duration::from_millis(300));
    s.frame("second")?;
    Ok(())
}
