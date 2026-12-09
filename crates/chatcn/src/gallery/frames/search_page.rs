//! Search page gallery.
use super::*;
/// Render the examples for this frame.
pub fn render() -> gui::Element {
    gui::component::once::component(|| {
        let cases = {
            [example(
                "Search results",
                search_page(
                    SearchPageProps::default()
                        .query("Which materials absorb sound?".into())
                        .highlight("quiet.example".into())
                        .answer(Some(SearchFrameAnswer {
                            text: "Soft panels absorb reflections.[1] Carpets can help too.[2]".into(),
                            cite: std::collections::BTreeMap::from([(1, "panel".into()), (2, "carpet".into())]),
                        }))
                        .results(vec![
                            SearchFrameResult {
                                id: "panel".into(),
                                domain: "quiet.example".into(),
                                title: "Choose acoustic panels".into(),
                                snippet: "Compare insulation materials.".into(),
                                ..SearchFrameResult::default()
                            },
                            SearchFrameResult {
                                id: "carpet".into(),
                                domain: "rooms.example".into(),
                                title: "Quiet rooms".into(),
                                snippet: "Different surfaces and their effects.".into(),
                                ..SearchFrameResult::default()
                            },
                        ]),
                ),
            )]
        };
        crate::gallery::page_frame("Search page", "", cases)
    })
    .into_element()
}
/// Advance the frame preview.
pub fn script(s: &mut gui::Scenario) -> Result<(), gui::ScenarioError> {
    s.frame("ready")?;
    s.frame("cited")?;
    Ok(())
}
