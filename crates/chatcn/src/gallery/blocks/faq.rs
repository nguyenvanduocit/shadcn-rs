//! FAQ gallery example.
use gui::component::once::component;
use gui::{Element, IntoElement, Scenario, ScenarioError, Signal};

use crate::blocks::{FaqAskStatus, FaqAsked, FaqItem, FaqProps, FaqVariant, faq};
use crate::gallery::{click_named, example, page_frame};

/// Mount the block and its deterministic fixture.
pub fn render() -> Element {
    component(|| {
        let asked = Signal::new(Vec::<FaqAsked>::new());
        let items = vec![
            FaqItem {
                id: "exports".into(),
                question: "Can I export reports?".into(),
                answer: "Yes. Choose **Download** from an open report.".into(),
                ..Default::default()
            },
            FaqItem {
                id: "storage".into(),
                question: "Where are drafts saved?".into(),
                answer: "Drafts stay in the workspace until you publish.".into(),
                ..Default::default()
            },
        ];
        page_frame(
            "FAQ",
            "Open a question, copy its link, or ask a follow-up.",
            [example(
                "Interactive example",
                faq(FaqProps::default()
                    .items(items)
                    .title("Help with your workspace".to_owned())
                    .variant(FaqVariant::Cards)
                    .numbered(true)
                    .linkable(true)
                    .page_url("https://example.com/help".to_owned())
                    .asked(move || asked.get())
                    .on_ask(move |question| {
                        asked.set(vec![FaqAsked {
                            id: "question-1".into(),
                            question,
                            status: FaqAskStatus::Answered,
                            answer: Some("Open the workspace menu to find this setting.".into()),
                            ..Default::default()
                        }])
                    })),
            )],
        )
    })
    .into_element()
}

/// Capture the significant states of the demo.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "faq-question")?;
    s.frame("open")?;
    click_named(s, "faq-copy-link")?;
    s.frame("copied")?;
    Ok(())
}
