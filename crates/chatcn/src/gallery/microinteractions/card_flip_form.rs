//! Gallery for card flip form.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{CardFlipFormProps, CardFlipValue, card_flip_form};

use gui::component::{once, show};
use gui::{Element, IntoElement, Scenario, ScenarioError};
use std::time::Duration;

/// Show the interaction in a scripted response.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("card-flip-form")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Card flip form",
            "",
            [example(
                "Card flip form",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        card_flip_form(
                            CardFlipFormProps::default()
                                .issuer("Hestia".into())
                                .submit_label("Pay $20.00".into())
                                .value(Some(CardFlipValue {
                                    number: "4242424242424242".into(),
                                    expiry: "08/29".into(),
                                    cvc: "317".into(),
                                }))
                                .on_submit(|_| {}),
                        )
                    },
                ),
            )],
        )
    })
    .into_element()
}
/// Capture the initial, active and settled states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    crate::gallery::click_named(s, "card-flip-cvc")?;
    s.wait(Duration::from_millis(180));
    s.frame("active")?;
    s.wait(Duration::from_millis(1460));
    s.frame("settled")?;
    Ok(())
}
