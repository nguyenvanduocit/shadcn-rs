//! Prompt enhancer: a support lead's draft to customers is rewritten, reviewed change by change and used, and the
//! states (too short, a rewrite under review, could not improve, disabled).

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div, text};

use crate::composer::{EnhanceRequest, PromptEnhancerProps, PromptInputProps, prompt_enhancer};
use crate::gallery::{example, page_frame};
use crate::theme::use_chatcn;

/// The demo's draft.
pub const DRAFT: &str =
    "write an email to customers about the checkout outage yesterday, say sorry and tell them what happened";

/// The demo's rewrite of a draft.
#[must_use]
pub fn rewrite(text: &str) -> String {
    if text == DRAFT {
        "Write a short email to customers about yesterday's checkout outage: apologize, explain what happened in \
         plain words, and say what we changed so it does not happen again."
            .to_owned()
    } else if text == "summarize the board deck and list risks" {
        "Summarize the Q3 board deck in five bullets, then list the three biggest risks with the slide each one comes \
         from."
            .to_owned()
    } else {
        text.to_owned()
    }
}

/// A rewrite answered after a pause.
fn answer(request: EnhanceRequest) {
    let out = rewrite(request.text());
    gui::clock::after(Duration::from_millis(900), move || request.answer(out.clone()));
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let demo = prompt_enhancer(PromptEnhancerProps::default().on_enhance(answer)).default_value(DRAFT);
        let state = |caption: &'static str, props: PromptEnhancerProps, value: &str| {
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .min_width(0.0)
                .child(text(caption).text_size(12.0).text_color(move || c.get().fg_subtle))
                .child(prompt_enhancer(props).default_value(value.to_owned()))
        };
        let board = "summarize the board deck and list risks";
        let states = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(24.0)
            .child(state(
                "Too short to improve yet",
                PromptEnhancerProps::default().on_enhance(answer),
                "board deck",
            ))
            .child(state(
                "Reviewing the rewrite",
                PromptEnhancerProps::default()
                    .on_enhance(answer)
                    .default_rewrite(Some(rewrite(board))),
                board,
            ))
            .child(state(
                "Could not improve",
                PromptEnhancerProps::default().on_enhance(|r: EnhanceRequest| {
                    gui::clock::after(Duration::from_millis(400), move || r.fail(""));
                }),
                board,
            ))
            .child(state(
                "Disabled",
                PromptEnhancerProps::default().prompt(PromptInputProps::default().disabled(true)),
                board,
            ));
        page_frame(
            "Prompt enhancer",
            "Improve rewrites the draft and shows the rewrite as a word diff: keep or drop each change, then use the \
             rewrite or keep your own words. Undo stays for six seconds.",
            [example("Support email", demo), example("States", states)],
        )
    })
    .into_element()
}

/// Improve, wait, drop a change, use the rewrite.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "prompt-enhancer-improve")?;
    s.settle()?;
    s.wait(Duration::from_millis(400));
    s.settle()?;
    s.frame("improving")?;
    s.wait(Duration::from_millis(600));
    s.settle()?;
    s.frame("reviewing")?;
    crate::gallery::click_named(s, "prompt-enhancer-change")?;
    s.settle()?;
    s.frame("a change dropped")?;
    crate::gallery::click_named(s, "prompt-enhancer-use")?;
    s.settle()?;
    s.frame("used")?;
    Ok(())
}
