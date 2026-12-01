//! Accordion headings and their panels, scoped to the root and section that own them.

use gui::component::once;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Animation, Bind, Div, Icon, div, icon};
use primitives::accordion::{Accordion, Section};
pub use primitives::accordion::{AccordionOptions, SectionItem};
use primitives::use_direction;

use crate::focus::StateLook;
use crate::part::{Brand, ScopedPart};
use crate::theme::{ColorRole, use_theme};

/// Brands children accepted by the section scope.
pub enum SectionParent {}
/// A completed section that can be returned only to its originating accordion.
pub struct AccordionItem<'s> {
    root: Div,
    brand: Brand<'s>,
}
/// A child accepted only by the matching section scope.
pub type SectionPart<'s> = ScopedPart<'s, SectionParent>;

/// Creates parts tied to one accordion instance.
pub struct AccordionCx<'s> {
    accordion: Accordion<String>,
    brand: Brand<'s>,
}

/// Creates parts tied to one section instance.
pub struct SectionCx<'s> {
    section: Section<String>,
    brand: Brand<'s>,
}

/// A single-selection accordion.
pub fn accordion<M>(
    value: impl Into<Bind<Option<String>>>,
    options: impl IntoValue<AccordionOptions, M>,
    body: impl for<'s> Fn(AccordionCx<'s>) -> Vec<AccordionItem<'s>> + 'static,
) -> Div {
    let value = value.into();
    let options = options.into_value();
    root(
        move || Accordion::single(once::use_model(value.clone()), options.clone(), use_direction(None)),
        body,
    )
}

/// A multiple-selection accordion.
pub fn accordion_multiple<M>(
    value: impl Into<Bind<Vec<String>>>,
    options: impl IntoValue<AccordionOptions, M>,
    body: impl for<'s> Fn(AccordionCx<'s>) -> Vec<AccordionItem<'s>> + 'static,
) -> Div {
    let value = value.into();
    let options = options.into_value();
    root(
        move || Accordion::multiple(once::use_model(value.clone()), options.clone(), use_direction(None)),
        body,
    )
}

fn root(
    mount: impl Fn() -> Accordion<String> + 'static,
    body: impl for<'s> Fn(AccordionCx<'s>) -> Vec<AccordionItem<'s>> + 'static,
) -> Div {
    let setup = std::rc::Rc::new(move || {
        let items = body(AccordionCx {
            accordion: mount(),
            brand: Default::default(),
        });
        gui::column(|column| {
            let mut items = items.into_iter().peekable();
            while let Some(item) = items.next() {
                column.hug(item.root.when(items.peek().is_none(), |d| d.border(0.0)));
            }
        })
    });
    div().named("accordion").child(once::component(move || setup()))
}

impl<'s> AccordionCx<'s> {
    /// A section and the parts built for it. Its options may be bound.
    pub fn item<M>(
        &self,
        options: impl IntoValue<SectionItem<String>, M>,
        body: impl for<'a> FnOnce(SectionCx<'a>) -> Vec<SectionPart<'a>>,
    ) -> AccordionItem<'s> {
        let section = self.accordion.section(options);
        let theme = use_theme();
        AccordionItem {
            root: div()
                .named("accordion-item")
                .border_bottom(1.0)
                .border_color(move || theme.color(ColorRole::Border))
                .children(
                    body(SectionCx {
                        section,
                        brand: Default::default(),
                    })
                    .into_iter()
                    .map(ScopedPart::take),
                ),
            brand: Default::default(),
        }
    }
}

impl<'s> SectionCx<'s> {
    /// Creates the labelled control that expands or collapses this section.
    pub fn trigger(&self, label: impl IntoElement) -> SectionPart<'s> {
        let section = self.section;
        let theme = use_theme();
        let trigger = div()
            .named("accordion-trigger")
            .display(Display::Flex)
            .flex(Flex::grow(1.0))
            .align_items(Align::Start)
            .justify_content(Justify::Between)
            .gap(16.0)
            .radius(8.0)
            .border(1.0)
            .border_color(gui::Color::TRANSPARENT)
            .padding_y(16.0)
            .text_align(TextAlign::Left)
            .text_size(14.0)
            .line_height(20.0)
            .font_weight(500)
            .transition(Properties::ALL)
            .with_interaction(|d, i| {
                d.underline(move || i.hovered())
                    .bound_focus_ring(i, || gui::Color::TRANSPARENT)
                    .dim_disabled(i, 0.5)
            })
            .child(label)
            .child(
                icon(Icon::ChevronDown)
                    .named("accordion-chevron")
                    .text_color(move || theme.color(ColorRole::MutedForeground))
                    .margin_top(2.0)
                    .transition(Properties::TRANSFORM)
                    .duration_ms(200.0)
                    .rotate(move || if section.is_open() { 180.0 } else { 0.0 }),
            );
        ScopedPart::new(
            section
                .header(div().named("accordion-header").display(Display::Flex))
                .child(section.trigger(trigger)),
        )
    }

    /// Wraps the body in a panel whose visibility follows the section trigger.
    pub fn content(&self, inner: impl IntoElement) -> SectionPart<'s> {
        let panel = div()
            .named("accordion-content")
            .overflow(Overflow::Hidden)
            .text_size(14.0)
            .line_height(20.0)
            .animation(Animation::accordion_down().after_mount(true))
            .exit_animation(Animation::accordion_up())
            .child(div().padding_top(0.0).padding_bottom(16.0).child(inner));
        ScopedPart::new(self.section.content(panel))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gui::{Modifiers, NamedKey, Scenario};
    use primitives::Availability;

    /// The label of the trigger holding focus, as a screen reader is told it.
    fn focused_trigger(s: &mut Scenario) -> Option<String> {
        let mut ts = gui::text::TextSystem::new();
        // Focus is the window's: read in a turn of it (ADR-0015).
        let focus = s.read(gui::focus::focused);
        let tree = gui::access::tree(s.last(), focus, 1.0, "w", &mut ts);
        let nodes: std::collections::HashMap<_, _> = tree.nodes.iter().cloned().collect();
        let focus = nodes.get(&tree.focus)?;
        focus.children().iter().find_map(|c| {
            nodes
                .get(c)
                .and_then(|n| n.label().or_else(|| n.value()).map(str::to_owned))
        })
    }

    fn key(s: &mut Scenario, k: NamedKey) {
        s.press(k, Modifiers::default());
        s.settle().expect("settled");
    }

    #[test]
    fn a_disabled_items_trigger_is_skipped_home_and_end_included() {
        let mut s = Scenario::measuring(
            || {
                accordion(Bind::default_value(None), AccordionOptions::default(), |root| {
                    ["A", "B", "C"]
                        .into_iter()
                        .map(|label| {
                            let mut options = SectionItem::new(label.to_lowercase());
                            options.availability = Availability::from_disabled(label == "C");
                            root.item(options, |item| vec![item.trigger(label)])
                        })
                        .collect()
                })
                .into_element()
            },
            400,
            300,
            1.0,
        )
        .expect("a scenario");
        s.settle().expect("settled");
        key(&mut s, NamedKey::Tab);
        assert_eq!(focused_trigger(&mut s).as_deref(), Some("A"));
        key(&mut s, NamedKey::End);
        assert_eq!(
            focused_trigger(&mut s).as_deref(),
            Some("B"),
            "End passes the disabled C"
        );
        key(&mut s, NamedKey::ArrowDown);
        assert_eq!(focused_trigger(&mut s).as_deref(), Some("A"), "ArrowDown wraps past C");
        key(&mut s, NamedKey::ArrowUp);
        assert_eq!(focused_trigger(&mut s).as_deref(), Some("B"));
        key(&mut s, NamedKey::Tab);
        assert_ne!(focused_trigger(&mut s).as_deref(), Some("C"), "Tab does not stop on C");
    }
}
