//! Accordion headings and their panels, scoped to the root and section that own them.

use gui::component::once;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Animation, Bind, Div, Icon, div, icon};
use primitives::accordion::{Accordion, Section};
pub use primitives::accordion::{AccordionOptions, SectionItem};
use primitives::use_direction;

use crate::design::{AccordionFrame, use_design};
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
    let design = use_design();
    let theme = use_theme();
    let boxed = move || matches!(design.accordion().frame, AccordionFrame::Boxed { .. });
    div()
        .named("accordion")
        .text_size(move || theme.text(design.text().body).size)
        .line_height(move || theme.text(design.text().body).line_height)
        .border(move || if boxed() { 1.0 } else { 0.0 })
        .border_color(move || boxed().then(|| theme.color(ColorRole::Border)))
        .overflow(move || if boxed() { Overflow::Hidden } else { Overflow::Visible })
        .radius(move || match design.accordion().frame {
            AccordionFrame::Divided { .. } => 0.0,
            AccordionFrame::Boxed { corner, .. } => theme.corner(corner),
        })
        .child(once::component(move || setup()))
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
        let design = use_design();
        AccordionItem {
            root: div()
                .named("accordion-item")
                .background(move || match design.accordion().frame {
                    AccordionFrame::Boxed { open, .. } if section.is_open() => Some(theme.ink(open)),
                    _ => None,
                })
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
        let design = use_design();
        let divided = move || matches!(design.accordion().frame, AccordionFrame::Divided { .. });
        let trigger = div()
            .named("accordion-trigger")
            .display(Display::Flex)
            .flex(Flex::grow(1.0))
            .align_items(Align::Start)
            .justify_content(Justify::Between)
            .gap(move || if divided() { 16.0 } else { 24.0 })
            .radius(move || {
                if divided() {
                    theme.corner(design.corners().control.default_size)
                } else {
                    0.0
                }
            })
            .border(1.0)
            .border_color(gui::Color::TRANSPARENT)
            .padding_x(move || horizontal_padding(design.accordion().frame))
            .padding_y(move || match design.accordion().frame {
                AccordionFrame::Divided { trigger_y } => trigger_y,
                AccordionFrame::Boxed { padding, .. } => padding,
            })
            .text_align(TextAlign::Left)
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
                    .margin_top(move || (theme.text(design.text().body).line_height - 16.0).max(0.0) / 2.0)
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
        let design = use_design();
        // The body frame follows the shared accordion design projection. Keep its inset inside
        // the animated clip so both enter and exit measure the padded natural height.
        let body = crate::base_parts::frame(div(), move |style| {
            style.padding_bottom(design.accordion().content_bottom)
        });
        let panel = div()
            .named("accordion-content")
            .overflow(Overflow::Hidden)
            .animation(Animation::accordion_down().after_mount(true))
            .exit_animation(Animation::accordion_up())
            .child(body.child(inner));
        // The inset belongs to the mounted section. Opening a panel reads
        // only its own state, including when the section's design changed.
        ScopedPart::new(
            div()
                .padding_x(move || horizontal_padding(design.accordion().frame))
                .child(self.section.content(panel)),
        )
    }
}

fn horizontal_padding(frame: AccordionFrame) -> f32 {
    match frame {
        AccordionFrame::Divided { .. } => 0.0,
        AccordionFrame::Boxed { padding, .. } => padding,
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

    fn node<'a>(scene: &'a Scenario, name: &str) -> &'a gui::layout::FrameNode {
        scene
            .last()
            .nodes
            .iter()
            .find(|n| n.name == Some(name))
            .expect("mounted accordion part")
    }

    #[test]
    fn boxed_frames_preserve_the_open_panel_and_focused_trigger() {
        use crate::design::Corner;
        use crate::theme::{Ink, RadiusStep, Tone};
        use gui::inspect::OUTSIDE;

        let mut s = Scenario::measuring(
            || {
                accordion(
                    Bind::default_value(Some("A".to_owned())),
                    AccordionOptions::default(),
                    |root| {
                        ["A", "B"]
                            .into_iter()
                            .map(|label| {
                                root.item(SectionItem::new(label.to_owned()), |item| {
                                    vec![item.trigger(label), item.content("Details")]
                                })
                            })
                            .collect()
                    },
                )
                .into_element()
            },
            400,
            300,
            1.0,
        )
        .expect("accordion");
        let design = use_design();
        let open = Tone::of(Ink::Alpha(ColorRole::Muted, 0.5));
        for (name, step, padding, radius) in [
            ("maia", RadiusStep::Xl2, 16.0, 18.0),
            ("mira", RadiusStep::Md, 8.0, 8.0),
            ("luma", RadiusStep::Xl2, 16.0, 18.0),
            ("rhea", RadiusStep::Xl2, 16.0, 18.0),
        ] {
            s.act("vega", || design.set(crate::design::VEGA));
            s.settle().expect("vega frame");
            if focused_trigger(&mut s).is_none() {
                key(&mut s, NamedKey::Tab);
            }
            let trigger = node(&s, "accordion-trigger").id;
            let panel = node(&s, "accordion-content").id;
            let before = gui::component::stats();
            s.act(name, || {
                design.update(|d| {
                    d.parts.accordion.content_bottom = padding + 3.0;
                    d.parts.accordion.frame = AccordionFrame::Boxed {
                        corner: Corner::Step(step),
                        padding,
                        open,
                    }
                })
            });
            s.settle().expect("boxed frame");
            assert_eq!(before, gui::component::stats());
            assert_eq!(focused_trigger(&mut s).as_deref(), Some("A"));
            let frame = node(&s, "accordion");
            assert_eq!(frame.look.shape.radii().top_left, radius);
            assert_eq!(frame.look.border.left, 1.0);
            let control = node(&s, "accordion-trigger");
            let body = node(&s, "accordion-content");
            assert_eq!((control.id, body.id), (trigger, panel));
            assert_eq!(control.look.border.top, 1.0);
            assert_eq!(
                control.content_box(OUTSIDE).y - control.bounds(OUTSIDE).y,
                padding + 1.0
            );
            assert_eq!(body.bounds(OUTSIDE).x - control.bounds(OUTSIDE).x, padding);
            let text = s
                .last()
                .nodes
                .iter()
                .find(|n| matches!(&n.content, gui::layout::Content::Text { content, .. } if content.as_ref() == "Details"))
                .expect("open panel text");
            assert_eq!(
                body.bounds(OUTSIDE).bottom() - text.bounds(OUTSIDE).bottom(),
                padding + 3.0
            );
            let rows: Vec<_> = s
                .last()
                .nodes
                .iter()
                .filter(|n| n.name == Some("accordion-item"))
                .collect();
            assert!(rows[0].clipper.is_some());
            assert_eq!(rows[0].look.background, Some(use_theme().ink(open)));
            assert_eq!(rows[1].look.background, None);
        }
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
