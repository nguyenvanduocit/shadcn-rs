//! Card (`ui/card`): a bordered surface with header, title, description,
//! action, content and footer slots.

use gui::prelude::*;
use gui::{Div, IntoElement, Track, div, text};

use crate::design::{Footer, use_design};
use crate::theme::{ColorRole, Tone, use_theme};
use std::{
    cell::{Cell, OnceCell},
    rc::Rc,
    sync::atomic::{AtomicBool, Ordering},
};

#[must_use]
fn card_node(footers: Rc<CardFooters>) -> Div {
    let (t, d) = (use_theme(), use_design());
    // `cn-card`: the edge is a ring (`ring-1`), drawn outside the box, so it takes no room.
    let node = div()
        .named("card")
        .background(t.bind_ink(Tone::role(ColorRole::Card)))
        .provide_content(move || {
            let mut content = gui::style::ContentStyle::default().color(Some(t.color(ColorRole::CardForeground)));
            if let Some(role) = d.card().body {
                t.text(role).apply_to(&mut content.text);
            }
            content
        })
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column);
    frame(node, move |style| {
        let pad = d.card().spacing;
        let framed = d.card().footer != Footer::Plain && footers.present();
        style
            .gap(pad)
            .radius(t.corner(d.card().corner))
            .ring(Ring::new(1.0, t.ink(d.card().elevation.ring)))
            .padding_top(pad)
            .padding_bottom(if framed { 0.0 } else { pad })
            .shadow(t.shadow(d.card().elevation.shadow))
    })
}

/// The header grid: title and description on the left, an optional
/// [`card_action`] in a column on the right.
#[must_use]
fn card_header() -> Div {
    let design = use_design();
    div()
        .named("card-header")
        .width_ignores_content()
        .display(Display::Grid)
        .grid_auto_rows(Track::MinContent)
        // A mounted action starts in column two and creates its implicit auto track.
        .grid_columns(vec![Track::Fr(1.0)])
        .align_items(Align::Start)
        .gap(move || design.card().header_gap)
        .padding_x(move || design.card().spacing)
}

#[must_use]
fn card_title(title: impl Into<String>) -> impl IntoElement {
    styled_title(text(title))
}

fn styled_title(title: gui::Text) -> gui::Element {
    let (theme, design) = (use_theme(), use_design());
    title
        .named("card-title")
        .grid_column_start(1)
        .into_element()
        .restyle(move |mut s| {
            theme.text(design.card().title).apply_to(&mut s.content.text);
            s
        })
}

#[must_use]
fn card_description(description: impl Into<String>) -> impl IntoElement {
    let (t, design) = (use_theme(), use_design());
    text(description)
        .named("card-description")
        .provide_content(t.bind_text(move || {
            let mut role = design.text().description;
            if let Some(leading) = design.card().description_leading {
                role.leading = leading;
            }
            role
        }))
        .text_color(t.bind_ink(Tone::role(ColorRole::MutedForeground)))
        .grid_column_start(1)
}

/// Sits top-right in the header, beside title and description.
#[must_use]
fn card_action() -> Div {
    div()
        .named("card-action")
        .grid_column_start(2)
        .grid_row_span(2)
        .grid_row_start(1)
        .align_self(Align::Start)
        .justify_self(Align::End)
}

#[must_use]
fn card_content() -> Div {
    let design = use_design();
    div().named("card-content").padding_x(move || design.card().spacing)
}

#[must_use]
fn card_footer() -> Div {
    let design = use_design();
    let theme = use_theme();
    let node = div()
        .named("card-footer")
        .display(Display::Flex)
        .align_items(Align::Center);
    frame(node, move |style| {
        let card = design.card();
        let style = style.padding_x(design.card().spacing);
        if card.footer == Footer::Plain {
            return style;
        }
        style
            .padding_y(design.card().spacing)
            .border_top(1.0)
            .border_color(theme.color(ColorRole::Border))
            .when(card.footer == Footer::Bar, |s| {
                s.background(theme.color(ColorRole::Muted).opacity(0.5))
                    .radius_bottom(theme.corner(card.corner))
            })
    })
}

use crate::base_parts::{Content, Parts, build, build_with_card_footer, frame};

/// The scope for the card builder.
#[non_exhaustive]
pub struct CardScope;

#[derive(Default)]
pub(crate) struct CardFooters {
    direct: Cell<bool>,
    sections: OnceCell<SectionFooters>,
}

#[derive(Clone, Copy)]
struct SectionFooters(gui::Registry<()>);

impl CardFooters {
    fn present(&self) -> bool {
        self.direct.get()
            || self
                .sections
                .get()
                .is_some_and(|footers| footers.0.with(|mut nodes| nodes.next().is_some()))
    }
}

#[derive(Clone, Copy)]
pub(crate) enum FooterOwner<'s> {
    Card(&'s CardFooters),
    Section(&'s AtomicBool),
}

/// The scope for the card header builder.
#[non_exhaustive]
pub struct CardHeaderScope;

#[must_use]
/// Builds the component from its parent-scoped parts.
///
/// ```compile_fail
/// shadcn::card(|card| card.header(|header| {
///     shadcn::kbd_group().child(header)
/// }));
/// ```
pub fn card(parts: impl for<'s> FnOnce(Parts<'s, CardScope>) -> Parts<'s, CardScope>) -> Div {
    let footers = Rc::new(CardFooters::default());
    build_with_card_footer(
        card_node(footers.clone()),
        CardScope,
        Some(FooterOwner::Card(&footers)),
        parts,
    )
}

/// Fills an existing behaviour container with sections of the enclosing card.
pub struct CardSection<'s>(SectionScope<'s>);

struct SectionScope<'s> {
    brand: crate::part::Brand<'s>,
    needs_footer_owner: &'s AtomicBool,
}

/// A filled section ready for the card that supplied its scope.
pub type FilledCardSection<'s> = crate::part::ScopedPart<'s, CardScope>;

impl<'s> CardSection<'s> {
    /// Fills the supplied section container with children scoped to this card.
    pub fn fill(
        self,
        node: Div,
        parts: impl for<'p> FnOnce(Parts<'p, CardScope>) -> Parts<'p, CardScope>,
    ) -> FilledCardSection<'s> {
        FilledCardSection::new(build_with_card_footer(
            node,
            CardScope,
            Some(FooterOwner::Section(self.0.needs_footer_owner)),
            parts,
        ))
    }

    /// Fill the section's root, then install the behaviour that owns its visibility.
    pub fn wrap<E: IntoElement>(
        self,
        node: Div,
        parts: impl for<'p> FnOnce(Parts<'p, CardScope>) -> Parts<'p, CardScope>,
        wrap: impl FnOnce(Div) -> E,
    ) -> FilledCardSection<'s> {
        FilledCardSection::new(wrap(build_with_card_footer(
            node,
            CardScope,
            Some(FooterOwner::Section(self.0.needs_footer_owner)),
            parts,
        )))
    }
}

impl Parts<'_, CardScope> {
    /// Appends a card section constructed in its own part scope.
    pub fn section(self, fill: impl for<'s> FnOnce(CardSection<'s>) -> FilledCardSection<'s>) -> Self {
        let needs_footer_owner = AtomicBool::new(false);
        let section = fill(CardSection(SectionScope {
            brand: Default::default(),
            needs_footer_owner: &needs_footer_owner,
        }))
        .take();
        if needs_footer_owner.load(Ordering::Relaxed) {
            match self.card_footer {
                Some(FooterOwner::Card(owner)) => {
                    let mounted = *owner.sections.get_or_init(|| SectionFooters(gui::Registry::new()));
                    return self.child(gui::component::once::component(move || {
                        gui::provide(mounted);
                        section
                    }));
                }
                Some(FooterOwner::Section(outer)) => outer.store(true, Ordering::Relaxed),
                None => {}
            }
        }
        self.child(section)
    }

    /// Appends the header with scoped slots for its title, description and action.
    pub fn header(self, parts: impl for<'s> FnOnce(Parts<'s, CardHeaderScope>) -> Parts<'s, CardHeaderScope>) -> Self {
        let node = card_header();
        self.child(build(node, CardHeaderScope, parts))
    }
    /// Places body content inside the card’s padded content region.
    pub fn content(self, parts: impl for<'s> FnOnce(Parts<'s, Content>) -> Parts<'s, Content>) -> Self {
        let node = card_content();
        self.child(build(node, Content, parts))
    }
    /// Adds the footer content below the main body.
    pub fn footer(self, parts: impl for<'s> FnOnce(Parts<'s, Content>) -> Parts<'s, Content>) -> Self {
        let node = build(card_footer(), Content, parts);
        match self.card_footer {
            Some(FooterOwner::Section(needs_owner)) => {
                needs_owner.store(true, Ordering::Relaxed);
                return self.child(gui::component::once::component(move || {
                    if let Some(owner) = gui::use_context::<SectionFooters>() {
                        owner.0.register(());
                    }
                    node
                }));
            }
            // A direct slot is installed with the card for its whole lifetime.
            Some(FooterOwner::Card(owner)) => owner.direct.set(true),
            None => {}
        }
        self.child(node)
    }
}

impl Parts<'_, CardHeaderScope> {
    /// Applies card-title styling to the supplied text node.
    pub fn title_text(self, title: gui::Text) -> Self {
        self.child(styled_title(title))
    }

    /// Adds the title using the component’s heading treatment.
    pub fn title(self, value: impl Into<String>) -> Self {
        self.child(card_title(value))
    }
    /// Supplies secondary text describing the component.
    pub fn description(self, value: impl Into<String>) -> Self {
        self.child(card_description(value))
    }
    /// Places controls in the action slot of the card header.
    pub fn action(self, parts: impl for<'s> FnOnce(Parts<'s, Content>) -> Parts<'s, Content>) -> Self {
        let node = card_action();
        self.child(build(node, Content, parts))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gui::{Scenario, Signal};

    #[test]
    fn intrinsic_flags_card_header_wraps_at_the_body_width() -> Result<(), gui::ScenarioError> {
        let mut scene = Scenario::measuring(
            || {
                div().child(
                    card(|c| {
                        c.header(|h| {
                            h.title("Verify your login").description(
                                "Enter the verification code we sent to your email address: m@example.com.",
                            )
                        })
                        .content(|body| body.child(div().width(144.0).height(20.0)))
                    })
                    .width(Length::FitContent),
                )
            },
            480,
            240,
            1.0,
        )?;
        for design in [crate::design::MIRA, crate::design::NOVA] {
            let width = 144.0 + design.parts.card.spacing * 2.0;
            scene.act("change card style", || use_design().set(design));
            scene.settle()?;
            let bounds = |name| {
                scene
                    .last()
                    .nodes
                    .iter()
                    .find(|n| n.name == Some(name))
                    .expect("card part")
                    .bounds(gui::inspect::OUTSIDE)
            };
            let content = bounds("card-content");
            let header = bounds("card-header");
            assert_eq!(bounds("card").width, width);
            assert_eq!(header.width, content.width);
            assert!(bounds("card-description").height > 24.0);
        }
        Ok(())
    }

    #[test]
    fn header_uses_the_action_track_only_while_the_action_is_mounted() -> Result<(), gui::ScenarioError> {
        let visible = Signal::new(false);
        let mut scene = Scenario::measuring(
            move || {
                div().child(
                    card(|c| {
                        c.header(|h| {
                            h.title("Personalization")
                                .description("Customize your experience by telling us more about yourself.")
                                .child(gui::component::show(
                                    move || visible.get(),
                                    || {
                                        card_action().child(
                                            crate::button(crate::ButtonVariant::Link, crate::ButtonSize::Default)
                                                .child("Sign Up"),
                                        )
                                    },
                                ))
                        })
                    })
                    .width(448.0),
                )
            },
            480,
            240,
            1.0,
        )?;
        scene.act("Rhea", || use_design().set(crate::design::RHEA));
        scene.settle()?;
        let desc = |s: &Scenario| {
            let node = s
                .last()
                .nodes
                .iter()
                .find(|n| n.name == Some("card-description"))
                .expect("description");
            (node.id, node.bounds(gui::inspect::OUTSIDE))
        };
        let initial = desc(&scene).0;
        for shown in [false, true, false, true] {
            scene.act("toggle card action", || visible.set(shown));
            scene.settle()?;
            let (id, bounds) = desc(&scene);
            assert_eq!(id, initial);
            let action = scene
                .last()
                .nodes
                .iter()
                .find(|n| n.name == Some("card-action"))
                .map(|n| n.bounds(gui::inspect::OUTSIDE));
            assert_eq!(action.is_some(), shown);
            if let Some(action) = action {
                assert!(action.width > 0.0);
                assert!((action.x - bounds.right() - 6.0).abs() < 0.01);
                assert!((bounds.width + 6.0 + action.width - 408.0).abs() < 0.01);
            } else {
                assert_eq!((bounds.width, bounds.height), (408.0, 20.0));
            }
        }
        Ok(())
    }

    #[test]
    fn app_text_in_design_roles_keeps_source_on_a_case_switch() -> Result<(), gui::ScenarioError> {
        use crate::design::Case;
        use crate::{BadgeVariant, ButtonSize, ButtonVariant, badge, button, navigation_menu_trigger_style};
        let mut scene = Scenario::measuring(
            || {
                div()
                    .child(button(ButtonVariant::Default, ButtonSize::Default).child(text("Button words")))
                    .child(badge(BadgeVariant::Default).child(text("Badge words")))
                    .child(navigation_menu_trigger_style(false).child(text("Nav words")))
                    .child(card(|c| {
                        c.header(|h| h.title_text(text("Title words")))
                            .content(|b| b.child(text("Body words")))
                    }))
                    .into_element()
            },
            400,
            300,
            1.0,
        )?;
        scene.settle()?;
        scene.act("uppercase roles", || {
            use_design().update(|d| {
                d.text.control.default_size.case = Case::Upper;
                d.parts.badge.text.case = Case::Upper;
                d.text.body.case = Case::Upper;
                d.parts.card.title.case = Case::Upper;
                d.parts.card.body = Some(d.parts.card.title);
            })
        });
        scene.settle()?;
        for source in ["Button words", "Badge words", "Nav words", "Title words", "Body words"] {
            assert!(scene.last().nodes.iter().any(|n| matches!(&n.content,
                gui::layout::Content::Text { content, text, .. } if content.as_ref() == source && text.case == gui::style::TextCase::Upper
            )), "{source}");
        }
        Ok(())
    }

    #[test]
    fn conditional_footer_owns_the_bottom_inset_only_while_mounted() {
        let visible = Signal::new(false);
        let mut scene = Scenario::measuring(
            move || {
                div()
                    .child(card(|c| {
                        c.content(|p| p.child("Body")).section(|s| {
                            s.wrap(
                                div(),
                                |p| p.footer(|f| f.child("Action")),
                                |section| gui::component::show(move || visible.get(), move || section.clone()),
                            )
                        })
                    }))
                    .into_element()
            },
            320,
            200,
            1.0,
        )
        .expect("card scene");
        scene.act("Nova", || {
            use_design().update(|d| {
                d.parts.card.footer = Footer::Bar;
                d.parts.card.spacing = 16.0;
            })
        });
        for shown in [false, true, false, true] {
            scene.act("toggle footer", || visible.set(shown));
            scene.frame("footer visibility").expect("frame");
            let node = |name| scene.last().nodes.iter().find(|n| n.name == Some(name));
            assert_eq!(node("card-footer").is_some(), shown);
            let card = node("card").expect("card").bounds(gui::inspect::OUTSIDE);
            let last = node(if shown { "card-footer" } else { "card-content" })
                .expect("last section")
                .bounds(gui::inspect::OUTSIDE);
            assert_eq!(card.bottom() - last.bottom(), if shown { 0.0 } else { 16.0 });
        }
    }
}
