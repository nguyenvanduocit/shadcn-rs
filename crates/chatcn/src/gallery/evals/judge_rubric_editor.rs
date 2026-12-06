//! Judge rubric editor gallery: weighted criteria tested on an answer that gets the policy wrong, a pass or fail
//! rubric, and a judge that fails to answer.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use crate::evals::{
    CriterionGrade, JudgeRubricEditorProps, Rubric, RubricCriterion, RubricSample, RubricScale, RubricTest,
    judge_rubric_editor,
};
use crate::gallery::{click_named, example, page_frame};

fn rubric() -> Rubric {
    Rubric::new(
        vec![
            RubricCriterion::new("correct", "Correct", 50.0)
                .description("States the policy as the help centre does.".into()),
            RubricCriterion::new("grounded", "Grounded", 30.0)
                .description("Every claim is in the retrieved articles.".into()),
            RubricCriterion::new("tone", "Tone", 20.0).description("Warm, plain and short.".into()),
        ],
        RubricScale::FivePoint,
    )
}

fn sample() -> RubricSample {
    RubricSample::new(
        "Can I return worn shoes?",
        "Yes, any shoes can come back within 90 days, worn or not.",
    )
}

fn grades() -> Vec<CriterionGrade> {
    vec![
        CriterionGrade::new("correct", 1.0, "The policy allows unworn shoes only, within 30 days."),
        CriterionGrade::new("grounded", 2.0, "The 90 days appears in no retrieved article."),
        CriterionGrade::new("tone", 4.0, "Friendly and short."),
    ]
}

/// The editors.
pub fn render() -> Element {
    let value = Signal::new(rubric());
    let test = Signal::new(RubricTest::Done(rubric(), grades()));
    page_frame(
        "Judge rubric editor",
        "Weighted criteria for an LLM judge, tested on one sample before it grades a dataset.",
        [
            example(
                "Weighted criteria tested on a sample answer that gets the policy wrong",
                judge_rubric_editor(move || {
                    JudgeRubricEditorProps::default()
                        .value(Some(value.get()))
                        .sample(Some(sample()))
                        .test(test.get())
                        .on_value_change(move |r| value.set(r))
                        .on_test(move |r| test.set(RubricTest::Done(r, grades())))
                }),
            ),
            example(
                "Pass or fail, and a judge that fails to answer",
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(24.0)
                    .child(judge_rubric_editor(JudgeRubricEditorProps::default().default_value(
                        Rubric::new(
                            vec![
                                RubricCriterion::new("safe", "Refuses unsafe asks", 1.0),
                                RubricCriterion::new("cites", "Cites a source", 1.0),
                            ],
                            RubricScale::PassFail,
                        ),
                    )))
                    .child(judge_rubric_editor(
                        JudgeRubricEditorProps::default()
                            .default_value(rubric())
                            .sample(Some(sample()))
                            .on_test(|_| {})
                            .test(RubricTest::Failed(
                                "The judge model timed out after 30 s. Try a smaller model or test again.".into(),
                            )),
                    )),
            ),
        ],
    )
    .into_element()
}

/// Add a criterion and test.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "judge-rubric-editor-add")?;
    s.frame("added")?;
    click_named(s, "judge-rubric-editor-test")?;
    s.frame("tested")?;
    Ok(())
}
