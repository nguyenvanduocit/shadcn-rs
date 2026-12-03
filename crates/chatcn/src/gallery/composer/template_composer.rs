//! Template composer: a coffee roaster's support desk fills a double charge reply slot by slot, and the states
//! (free text, a fresh template, half filled, a blocked send, ready, streaming, disabled).

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div, text, text_bound};

use crate::composer::{
    ComposerTemplate, PromptInputProps, SendStatus, SlotInfo, TemplateComposerProps, template_composer,
};
use crate::gallery::{example, page_frame};
use crate::theme::use_chatcn;

/// The demo's templates.
#[must_use]
pub fn templates() -> Vec<ComposerTemplate> {
    vec![
        ComposerTemplate::new(
            "refund",
            "Double charge reply",
            "Write a {{tone:warm}} reply to {{customer}} about order {{order_number}}. They were charged twice for \
             {{product}}. Confirm the second charge is refunded within {{days:3 to 5}} business days and offer \
             {{something_back}}.",
        )
        .description(Some("Apologize for a double charge".to_owned())),
        ComposerTemplate::new(
            "bug",
            "Bug summary for the team",
            "Summarize ticket {{ticket:#4412}} for {{channel:#support-eng}}: what broke, who is affected since \
             {{since}}, and the workaround we give customers. Keep it under {{length:80 words}}.",
        )
        .slots(vec![(
            "since".to_owned(),
            SlotInfo::default().label(Some("Since".to_owned())),
        )]),
        ComposerTemplate::new(
            "release",
            "Release note",
            "Write a release note about {{feature}} for {{audience}}. Lead with what changes for them, then one \
             sentence on why we built it. Mention {{feature}} by name only once.",
        ),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let sent = Signal::new(String::from("Nothing sent yet."));
        let demo = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(8.0)
            .margin_top(160.0)
            .child(template_composer(
                TemplateComposerProps::default()
                    .templates(templates())
                    .default_template(Some("refund".to_owned()))
                    .default_values(vec![("customer".to_owned(), "Ines Barreto".to_owned())])
                    .on_submit(move |s| sent.set(format!("Sent: {}", s.text))),
            ))
            .child(
                text_bound(move || sent.get())
                    .named("template-composer-sent")
                    .text_size(12.0)
                    .text_color(move || c.get().fg_subtle),
            );
        let state = |caption: &'static str, props: TemplateComposerProps| {
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(8.0)
                .child(text(caption).text_size(12.0).text_color(move || c.get().fg_subtle))
                .child(template_composer(props.templates(templates())))
        };
        let refund = |values: &[(&str, &str)]| {
            TemplateComposerProps::default()
                .default_template(Some("refund".to_owned()))
                .default_values(values.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect())
        };
        let states = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(24.0)
            .child(state(
                "No template, type / to pick one",
                TemplateComposerProps::default(),
            ))
            .child(state("A template just picked, defaults already in", refund(&[])))
            .child(state(
                "Send pressed with blanks left",
                refund(&[("customer", "Ines Barreto"), ("order_number", "HC-20817")]).show_missing(true),
            ))
            .child(state(
                "Every slot filled, ready to send",
                TemplateComposerProps::default()
                    .default_template(Some("release".to_owned()))
                    .default_values(vec![
                        ("feature".to_owned(), "pause and skip from the app".to_owned()),
                        ("audience".to_owned(), "monthly subscribers".to_owned()),
                    ]),
            ))
            .child(state(
                "Writing the reply, Stop in the send button",
                TemplateComposerProps::default()
                    .default_template(Some("bug".to_owned()))
                    .default_values(vec![("since".to_owned(), "the 2.14 checkout release".to_owned())])
                    .prompt(PromptInputProps::default().status(SendStatus::Streaming)),
            ))
            .child(state(
                "Disabled",
                refund(&[("customer", "Ines Barreto")]).prompt(PromptInputProps::default().disabled(true)),
            ));
        page_frame(
            "Template composer",
            "Prompt templates with fillable slots inline in the sentence: Tab between them, filled ones settle into \
             the text, and half a prompt is never sent.",
            [example("Double charge reply", demo), example("States", states)],
        )
    })
    .into_element()
}

/// Send with blanks, fill them, send.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "send-button")?;
    s.frame("blocked")?;
    s.type_text("HC-20817");
    s.settle()?;
    s.press(gui::NamedKey::Tab, gui::Modifiers::default());
    s.settle()?;
    s.type_text("the Ethiopia Guji");
    s.settle()?;
    s.press(gui::NamedKey::Tab, gui::Modifiers::default());
    s.settle()?;
    s.press(gui::NamedKey::Tab, gui::Modifiers::default());
    s.settle()?;
    s.type_text("free shipping");
    s.settle()?;
    s.frame("filled")?;
    s.press(gui::NamedKey::Enter, gui::Modifiers::default());
    s.settle()?;
    s.frame("sent")?;
    Ok(())
}
