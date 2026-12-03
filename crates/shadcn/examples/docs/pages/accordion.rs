use gui::prelude::*;
use gui::{Modifiers, NamedKey, ScenarioError, text};
use shadcn::{AccordionOptions, SectionItem, accordion};

use crate::{Render, Shot, demo, motion_frames, page};

const ITEMS: [(&str, &str, &str); 3] = [
    (
        "shipping",
        "What are your shipping options?",
        "We offer standard (5-7 days), express (2-3 days), and overnight shipping. Free shipping on international orders.",
    ),
    (
        "returns",
        "What is your return policy?",
        "Returns accepted within 30 days. Items must be unused and in original packaging. Refunds processed within 5-7 business days.",
    ),
    (
        "support",
        "How can I contact customer support?",
        "Reach us via email, live chat, or phone. We respond within 24 hours during business days.",
    ),
];

pub fn render() -> Render {
    let sections = accordion(
        gui::Bind::default_value(Some("shipping".to_owned())),
        AccordionOptions::default().collapsible(true),
        |root| {
            ITEMS
                .iter()
                .map(|&(value, title, body)| {
                    root.item(SectionItem::new(value.to_owned()), |item| {
                        vec![item.trigger(title), item.content(text(body))]
                    })
                })
                .collect()
        },
    )
    .max_width(512.0);
    page("Accordion", demo("AccordionDemo.vue", sections))
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("default shipping open")?;
    let (x, y) = s.locate("What is your return policy?")?;
    s.hover(x, y);
    s.frame("hover returns")?;
    s.click_text("What is your return policy?")?;
    s.frame("clicked returns, shipping closes")?;
    s.click_text("What is your return policy?")?;
    s.frame("clicked returns again, all closed")?;
    // The clicks left focus on returns.
    s.press(NamedKey::Tab, Modifiers::default());
    s.frame("tab moves to support")?;
    s.press(NamedKey::ArrowDown, Modifiers::default());
    s.frame("arrow down wraps to shipping")?;
    s.press(NamedKey::Enter, Modifiers::default());
    s.frame("enter opens shipping")?;
    s.press(NamedKey::Home, Modifiers::default());
    s.press(NamedKey::ArrowDown, Modifiers::default());
    s.press(NamedKey::Space, Modifiers::default());
    s.frame("home, down, space opens returns")?;
    motion_frames(s, "closing returns, opening support", &[0, 50, 100, 200], |s| {
        s.click_text("How can I contact customer support?")
    })?;
    Ok(())
}
