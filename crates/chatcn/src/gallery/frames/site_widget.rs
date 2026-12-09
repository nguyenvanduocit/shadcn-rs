//! Site widget gallery.
use super::*;
/// Render the examples for this frame.
pub fn render() -> gui::Element {
    gui::component::once::component(|| {
        let cases = {
            let stream = sample_stream();
            [example(
                "Support site",
                site_widget(
                    SiteWidgetProps::default()
                        .nudge(Some("Need help finding a plan?".into()))
                        .chips(vec!["Billing".into(), "Talk to a person".into()]),
                    widget_message(
                        WidgetAuthor::Assistant,
                        "Wren",
                        move || stream.status() == crate::StreamStatus::Submitted,
                        text_bound(move || {
                            stream
                                .messages()
                                .last()
                                .map_or_else(String::new, crate::ChatcnMessage::text)
                        }),
                    ),
                ),
            )]
        };
        crate::gallery::page_frame("Site widget", "", cases)
    })
    .into_element()
}
/// Advance the frame preview.
pub fn script(s: &mut gui::Scenario) -> Result<(), gui::ScenarioError> {
    s.frame("ready")?;
    s.wait(Duration::from_millis(900));
    s.frame("nudge")?;
    crate::gallery::click_named(s, "site-widget-launcher")?;
    s.frame("open")?;
    s.press(NamedKey::Escape, gui::Modifiers::default());
    s.frame("closed")?;
    Ok(())
}
