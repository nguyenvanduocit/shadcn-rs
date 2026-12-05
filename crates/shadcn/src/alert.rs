//! Alert (`ui/alert`): a callout with an optional icon, a title and a
//! description, in two variants.

use gui::prelude::*;
use gui::shape::EdgeBar;
use gui::{Div, Icon, Side, Text, Track, div, icon};

use crate::design::AlertKind;
use crate::theme::{ColorRole, Tone, use_theme};

/// Selects the visual treatment applied to the alert.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum AlertVariant {
    /// Uses card-foreground text for the alert and muted foreground for its description.
    #[default]
    Default,
    /// Uses the destructive theme colour to indicate danger.
    Destructive,
}

/// The alert box. With an `icon` it has the icon column on the left
/// (`has-[>svg]:grid-cols-[auto_1fr] has-[>svg]:gap-x-2.5`, style-vega.css:46);
/// add [`alert_title`] and [`alert_description`] with `.child`.
#[must_use]
fn alert_node(variant: AlertVariant, icon_name: Option<Icon>) -> Div {
    let t = use_theme();
    let design = crate::use_design();
    let icon_column = if icon_name.is_some() { 16.0 } else { 0.0 };
    let d = div()
        .named("alert")
        .position(Position::Relative)
        .width(pct(100.0))
        .radius(move || t.corner(design.alert().corner))
        .border(1.0)
        .border_color(t.bind_ink(Tone::role(ColorRole::Border)))
        .edge_bar(move || {
            (design.alert().kind == AlertKind::Striped).then(|| {
                let role = match variant {
                    AlertVariant::Default => ColorRole::Foreground,
                    AlertVariant::Destructive => ColorRole::Destructive,
                };
                EdgeBar::new(Side::Left, 2.0, t.color(role))
            })
        })
        .padding_x(move || {
            let [x, _] = design.alert().padding;
            x
        })
        .padding_y(move || {
            let [_, y] = design.alert().padding;
            y
        })
        .provide_content(t.bind_text(move || design.text().body))
        .display(Display::Grid)
        .grid_columns(vec![Track::Px(icon_column), Track::Fr(1.0)])
        .when(icon_name.is_some(), |d| d.column_gap(move || design.alert().icon_gap))
        .row_gap(move || design.alert().row_gap)
        .align_items(Align::Start)
        .background(t.bind_ink(Tone::role(ColorRole::Card)));
    let d = match variant {
        AlertVariant::Default => d.text_color(t.bind_ink(Tone::role(ColorRole::CardForeground))),
        AlertVariant::Destructive => d.text_color(t.bind_ink(Tone::role(ColorRole::Destructive))),
    };
    // `*:[svg]:row-span-2 *:[svg]:translate-y-0.5 *:[svg]:text-current`
    // (style-vega.css:46): the icon takes the alert's colour and spans two rows,
    // so a title alone still gets the preset's row gap; its 2px nudge
    // down is a top margin, which moves it the same without growing the 20px
    // first row.
    d.when_some(icon_name, |d, i| {
        d.child(
            icon(i)
                .named("alert-icon")
                .grid_row_span(2)
                .margin_top(move || design.alert().icon_top),
        )
    })
}

#[must_use]
fn alert_title(title: impl Into<String>) -> Text {
    let theme = use_theme();
    let design = crate::use_design();
    let role = move || design.alert().title;
    // `cn-alert-title`: `font-medium` only, no `tracking-tight`, `line-clamp-1` or
    // `min-h-4` (style-vega.css:57-59).
    gui::text(title)
        .provide_content(theme.bind_text(role))
        .named("alert-title")
        .grid_column_start(2)
}

/// The description under the title; pass the alert's `variant`, whose colour
/// it takes (`*:data-[slot=alert-description]:text-destructive/90`). A
/// paragraph before more content has `mb-4` (`[&_p:not(:last-child)]:mb-4`,
/// style-vega.css:62).
#[must_use]
fn alert_description(variant: AlertVariant) -> Div {
    let t = use_theme();
    let design = crate::use_design();
    let color = move || match variant {
        AlertVariant::Default => t.color(ColorRole::MutedForeground),
        AlertVariant::Destructive => t.color(ColorRole::Destructive).opacity(0.9),
    };
    div()
        .named("alert-description")
        .provide_content(t.bind_text(move || design.text().description))
        .text_color(color)
        .grid_column_start(2)
}

use crate::base_parts::{Parts, build};

/// The scope for the alert builder.
pub struct AlertScope(AlertVariant);

/// Body content in an alert.
#[non_exhaustive]
pub struct AlertDescription;

impl Parts<'_, AlertDescription> {
    /// Add a sequence of paragraphs with this preset's paragraph spacing.
    pub fn paragraphs<E: IntoElement>(self, paragraphs: impl IntoIterator<Item = E>) -> Self {
        let design = crate::use_design();
        self.children(paragraphs.into_iter().enumerate().map(move |(i, p)| {
            div()
                .when(i > 0, |d| d.margin_top(move || design.alert().paragraph_gap))
                .child(p)
        }))
    }
}

#[must_use]
/// Builds the component from its parent-scoped parts.
///
/// ```compile_fail
/// shadcn::alert(shadcn::AlertVariant::Default, None, |alert| alert.action(|action| action));
/// ```
pub fn alert(
    variant: AlertVariant,
    icon_name: Option<Icon>,
    parts: impl for<'s> FnOnce(Parts<'s, AlertScope>) -> Parts<'s, AlertScope>,
) -> Div {
    build(alert_node(variant, icon_name), AlertScope(variant), parts)
}

impl Parts<'_, AlertScope> {
    /// Adds the title using the component’s heading treatment.
    pub fn title(self, value: impl Into<String>) -> Self {
        self.child(alert_title(value))
    }
    /// Supplies secondary text describing the component.
    pub fn description(
        self,
        parts: impl for<'s> FnOnce(Parts<'s, AlertDescription>) -> Parts<'s, AlertDescription>,
    ) -> Self {
        let node = alert_description(self.kind.0);
        self.child(build(node, AlertDescription, parts))
    }
}
