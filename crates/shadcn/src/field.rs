//! Field (`ui/field`): a form control with its label, description and
//! error, and the sets and groups that stack fields.
//!
//! shadcn spaces a description by its siblings with CSS selectors
//! (`last:mt-0 nth-last-2:-mt-1 [[data-variant=legend]+&]:-mt-1.5`) and a set
//! by what it holds (`has-[>[data-slot=checkbox-group]]:gap-3`). A
//! [`FieldStack`] knows its children's kinds, so it applies those rules when
//! it becomes an element.

use gui::prelude::*;
use gui::{Div, Element, Fluent, IntoElement, Span, Style, Styled, div, text};

use crate::form::Prop;
use crate::label::label;
use crate::separator::{Orientation, separator};
use crate::theme::use_theme;
use gui::value::IntoValue;

/// Chooses how the label and control are placed relative to each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum FieldOrientation {
    /// Label above the control.
    #[default]
    Vertical,
    /// Control and label on one row (a checkbox, a switch, buttons).
    Horizontal,
    /// Label above the control in a narrow group, on one row with it once
    /// the group is `@md` (28rem) wide, each child as wide as its content.
    /// `gui` has no container queries, and a field group in a desktop window
    /// is past `@md`, so it is always the row.
    Responsive,
}

/// How a fieldset legend reads (`data-variant`); none uses the legend variant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum FieldLegendVariant {
    /// Uses the legend role and reduces the gap before a following description.
    Legend,
    /// Uses the legend label role.
    Label,
}

/// What a [`FieldStack`] holds; anything that is an element is one.
pub struct FieldChild(Kind);

enum Kind {
    Legend { pulls_up: Prop<bool>, el: Div },
    Description(Div),
    Errors(Prop<Vec<String>>),
    Choices(Element),
    Content(Div),
    Other(Element),
}

/// Something a [`FieldStack`] can hold.
pub trait IntoFieldChild {
    /// Converts the child while preserving its role in field layout.
    fn into_field_child(self) -> FieldChild;
}

impl<T: IntoElement> IntoFieldChild for T {
    fn into_field_child(self) -> FieldChild {
        FieldChild(Kind::Other(self.into_element()))
    }
}

enum StackKind {
    Field(Prop<FieldOrientation>),
    Set,
    Content,
}

/// A field, a field set or a field's content column: a stack that places
/// its descriptions by their siblings.
pub struct FieldStack {
    kind: StackKind,
    root: Div,
    children: Vec<FieldChild>,
}

impl FieldStack {
    fn new(kind: StackKind, root: Div) -> Self {
        Self {
            kind,
            root,
            children: Vec::new(),
        }
    }

    /// Adds the supplied child at this position in the component.
    #[must_use]
    pub fn child(mut self, child: impl IntoFieldChild) -> Self {
        // Nothing (a `None`, as Vue's `v-if` leaves a comment) is no sibling.
        let child = child.into_field_child();
        if !matches!(child.0, Kind::Other(Element::Empty)) {
            self.children.push(child);
        }
        self
    }

    fn build(self) -> Div {
        let holds_choices = self.children.iter().any(|c| matches!(c.0, Kind::Choices(_)));
        let orientation = match &self.kind {
            StackKind::Field(value) => Some(value.clone()),
            _ => None,
        };
        let is_set = matches!(self.kind, StackKind::Set);
        let mut root = match self.kind {
            StackKind::Set if holds_choices => self.root.gap(12.0),
            _ => self.root,
        };
        let count = self.children.len();
        // Empty error lists occupy no slot. Only descriptions with at most one
        // unconditional sibling after them can become the next-to-last child.
        let mut fixed = 0usize;
        let mut errors = Vec::new();
        let mut tails = vec![None; count];
        for (child, tail) in self.children.iter().zip(tails.iter_mut()).rev() {
            match &child.0 {
                Kind::Errors(messages) if fixed < 2 => errors.push(messages.clone()),
                Kind::Errors(_) => {}
                kind => {
                    if matches!(kind, Kind::Description(_)) && fixed < 2 {
                        *tail = Some((fixed, errors.clone()));
                    }
                    fixed = fixed.saturating_add(1);
                }
            }
        }
        let mut after_legend: Option<Prop<bool>> = None;
        let mut out = Vec::with_capacity(count);
        for (i, FieldChild(kind)) in self.children.into_iter().enumerate() {
            let pulls_up = match &kind {
                Kind::Legend { pulls_up, .. } => Some(pulls_up.clone()),
                _ => None,
            };
            out.push(match kind {
                Kind::Description(d) => match (after_legend.take(), tails.get_mut(i).and_then(Option::take)) {
                    (legend, Some((fixed, errors))) => d
                        .margin_top(move || {
                            let visible = errors
                                .iter()
                                .filter(|p| p.get().iter().any(|s| !s.is_empty()))
                                .take(2)
                                .count();
                            match fixed.saturating_add(visible) {
                                0 => 0.0,
                                1 => -4.0,
                                _ if legend.as_ref().is_some_and(Prop::get) => -6.0,
                                _ => 0.0,
                            }
                        })
                        .into_element(),
                    (Some(legend), None) => d
                        .margin_top(move || if legend.get() { -6.0 } else { 0.0 })
                        .into_element(),
                    (None, None) => d.into_element(),
                },
                Kind::Errors(errors) => FieldError(errors).into_element(),
                Kind::Legend { el, .. } if is_set => {
                    // A fieldset's legend sits outside the flex layout. Discount the
                    // resolved gap, including an app override, from its bottom margin.
                    let (style, bindings) = root.style_and_bindings();
                    let base = style.clone();
                    let bindings = bindings.cloned().unwrap_or_default();
                    el.into_element().restyle(move |style| {
                        let mut parent = base.clone();
                        bindings.apply_to(&mut parent);
                        let margin = style.margin.bottom;
                        match margin {
                            Length::Px(px) => style.margin_bottom(px - parent.row_gap),
                            _ => style,
                        }
                    })
                }
                Kind::Legend { el, .. } => el.into_element(),
                Kind::Content(el) => el.into_element(),
                Kind::Choices(el) => el,
                Kind::Other(el) => el,
            });
            // `@md/field-group:[&>*]:w-auto`: a control drops its `w-full`.
            if let (Some(value), Some(el)) = (orientation.as_ref(), out.last_mut()) {
                match &value.0 {
                    gui::value::Value::Fixed(FieldOrientation::Responsive) => {
                        *el = std::mem::take(el).restyle(|style| style.width(Length::Auto));
                    }
                    gui::value::Value::Bound(read) => {
                        let read = read.clone();
                        *el = std::mem::take(el).restyle(move |style| {
                            if read() == FieldOrientation::Responsive {
                                style.width(Length::Auto)
                            } else {
                                style
                            }
                        });
                    }
                    _ => {}
                }
            }
            after_legend = pulls_up;
        }
        root.children(out)
    }
}

impl Fluent for FieldStack {}

impl Styled for FieldStack {
    fn style_and_bindings(&mut self) -> (&mut Style, Option<&mut gui::value::Bindings>) {
        self.root.style_and_bindings()
    }
}

impl IntoElement for FieldStack {
    fn into_element(self) -> Element {
        let align_content = match &self.kind {
            StackKind::Field(o) if self.children.iter().any(|c| matches!(c.0, Kind::Content(_))) => Some(o.clone()),
            _ => None,
        };
        let root = self.build().into_element();
        match align_content {
            Some(o) => root.restyle(move |style| {
                style.when(o.get() != FieldOrientation::Vertical, |s| s.align_items(Align::Start))
            }),
            None => root,
        }
    }
}

/// One field: `invalid` turns its text destructive (`data-[invalid=true]`).
#[must_use]
pub fn field<O, M>(orientation: impl IntoValue<FieldOrientation, O>, invalid: impl IntoValue<bool, M>) -> FieldStack {
    let t = crate::use_theme();
    let design = crate::use_design();
    let invalid = crate::form::Prop(invalid.into_value());
    let d = div()
        .named("field")
        .display(Display::Flex)
        .width(pct(100.0))
        .gap(move || design.space().s3)
        .text_color(move || invalid.get().then(|| t.color(crate::theme::ColorRole::Destructive)));
    let orientation = Prop(orientation.into_value());
    let d = d
        .align_items(orientation.map(|o| {
            if *o == FieldOrientation::Vertical {
                Align::Stretch
            } else {
                Align::Center
            }
        }))
        .flex_direction(orientation.map(|o| match o {
            FieldOrientation::Vertical => FlexDirection::Column,
            _ => FlexDirection::Row,
        }));
    FieldStack::new(StackKind::Field(orientation), d)
}

/// The column beside a horizontal field's control: a title over a description.
#[must_use]
pub fn field_content() -> FieldContent {
    let design = crate::design::use_design();
    FieldContent(FieldStack::new(
        StackKind::Content,
        div()
            .named("field-content")
            .display(Display::Flex)
            .flex(Flex::grow(1.0))
            .flex_direction(FlexDirection::Column)
            .gap(move || design.space().s1)
            .line_height(LineHeight::Relative(1.375)),
    ))
}

/// A [`field_content`] column; it goes into a field, which aligns to its top.
pub struct FieldContent(FieldStack);

impl FieldContent {
    /// Adds the supplied child at this position in the component.
    #[must_use]
    pub fn child(self, child: impl IntoFieldChild) -> Self {
        Self(self.0.child(child))
    }
}

impl Fluent for FieldContent {}

impl Styled for FieldContent {
    fn style_and_bindings(&mut self) -> (&mut Style, Option<&mut gui::value::Bindings>) {
        self.0.style_and_bindings()
    }
}

impl IntoFieldChild for FieldContent {
    fn into_field_child(self) -> FieldChild {
        FieldChild(Kind::Content(self.0.build()))
    }
}

/// A `<fieldset>`: a legend, a description and the fields they head.
#[must_use]
pub fn field_set() -> FieldStack {
    let design = crate::use_design();
    FieldStack::new(
        StackKind::Set,
        div()
            .named("field-set")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(move || design.space().s6),
    )
}

/// Fields stacked with room between them.
#[must_use]
pub fn field_group() -> Div {
    let design = crate::use_design();
    div()
        .named("field-group")
        .width(pct(100.0))
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(move || design.field_layout().group_gap)
}

/// A group of checkbox fields, set close together
/// (`FieldGroup data-slot="checkbox-group"`).
#[must_use]
pub fn field_checkbox_group() -> FieldChoices {
    field_choices(field_group().gap(12.0))
}

/// Mark `group` (a radio group, a checkbox group) as the choices of a field
/// set, which then sets its children closer.
#[must_use]
pub fn field_choices<G: Styled + IntoElement>(group: G) -> FieldChoices<G> {
    FieldChoices(group)
}

/// A group of choices; add its fields with `.child`.
pub struct FieldChoices<G = Div>(G);

impl FieldChoices<Div> {
    /// Adds the supplied child at this position in the component.
    #[must_use]
    pub fn child(self, child: impl IntoElement) -> Self {
        Self(self.0.child(child))
    }
}

impl<G: Styled> Fluent for FieldChoices<G> {}

impl<G: Styled> Styled for FieldChoices<G> {
    fn style_and_bindings(&mut self) -> (&mut Style, Option<&mut gui::value::Bindings>) {
        self.0.style_and_bindings()
    }
}

impl<G: Styled + IntoElement> IntoFieldChild for FieldChoices<G> {
    fn into_field_child(self) -> FieldChild {
        FieldChild(Kind::Choices(self.0.into_element()))
    }
}

/// A field set's title.
#[must_use]
pub fn field_legend<T, V>(
    title: impl IntoValue<String, T>,
    variant: impl IntoValue<Option<FieldLegendVariant>, V>,
) -> FieldLegend {
    let variant = Prop(variant.into_value());
    let design = crate::use_design();
    let d = div()
        .named("field-legend")
        .margin_bottom(move || design.field_layout().legend_margin)
        .child(Prop(title.into_value()).text());
    let choice = variant.clone();
    let t = use_theme();
    let d = d.provide_content(t.bind_text(move || {
        let roles = design.text();
        if choice.get() == Some(FieldLegendVariant::Label) {
            roles.legend_label
        } else {
            roles.legend
        }
    }));
    FieldLegend {
        pulls_up: Prop(gui::value::Value::Bound(std::rc::Rc::new(move || {
            variant.get() != Some(FieldLegendVariant::Label)
        }))),
        el: d,
    }
}

/// A [`field_legend`].
pub struct FieldLegend {
    pulls_up: Prop<bool>,
    el: Div,
}

impl Fluent for FieldLegend {}

impl Styled for FieldLegend {
    fn style_and_bindings(&mut self) -> (&mut Style, Option<&mut gui::value::Bindings>) {
        self.el.style_and_bindings()
    }
}

impl IntoFieldChild for FieldLegend {
    fn into_field_child(self) -> FieldChild {
        FieldChild(Kind::Legend {
            pulls_up: self.pulls_up,
            el: self.el,
        })
    }
}

/// Help text under (or over) a control, one paragraph: add more text, a
/// styled [`gui::span`] or a [`FieldDescription::link`] inside it with `.span`.
#[must_use]
pub fn field_description<M>(description: impl IntoValue<String, M>) -> FieldDescription {
    let t = use_theme();
    let design = crate::use_design();
    FieldDescription {
        el: div()
            .named("field-description")
            .text_color(move || t.colors().muted_foreground)
            .text_size(move || t.text(design.text().description).size)
            .line_height(LineHeight::Relative(1.5))
            .font_weight(400),
        prefix: Prop(description.into_value()),
        spans: Vec::new(),
    }
}

/// A [`field_description`].
pub struct FieldDescription {
    el: Div,
    prefix: Prop<String>,
    spans: Vec<DescriptionSpan>,
}

#[derive(Clone)]
enum DescriptionSpan {
    Styled(Box<Span>),
    Link(Prop<String>),
}

impl FieldDescription {
    /// Append `span` to the paragraph.
    #[must_use]
    pub fn span(mut self, span: impl Into<Span>) -> Self {
        self.spans.push(DescriptionSpan::Styled(Box::new(span.into())));
        self
    }

    /// Append a link (Vue's `[&>a]:underline [&>a]:underline-offset-4`).
    #[must_use]
    pub fn link<M>(mut self, label: impl IntoValue<String, M>) -> Self {
        self.spans.push(DescriptionSpan::Link(Prop(label.into_value())));
        self
    }

    fn into_div(self) -> Div {
        let Self { el, prefix, spans } = self;
        if spans.is_empty() {
            return el.child(prefix.text());
        }
        let links: Vec<_> = spans
            .iter()
            .filter_map(|span| match span {
                DescriptionSpan::Link(label) => Some(label.clone()),
                DescriptionSpan::Styled(_) => None,
            })
            .collect();
        let paragraph = move |prefix: &str, labels: &[String]| {
            let mut labels = labels.iter();
            spans.iter().fold(text(prefix), |out, span| match span {
                DescriptionSpan::Styled(styled) => out.span(styled.as_ref().clone()),
                DescriptionSpan::Link(_) => match labels.next() {
                    Some(label) => out.span(gui::span(label).underline(true).underline_offset(4.0)),
                    None => out,
                },
            })
        };
        let fixed = matches!(prefix.0, gui::value::Value::Fixed(_))
            && links.iter().all(|l| matches!(l.0, gui::value::Value::Fixed(_)));
        let words = move || (prefix.get(), links.iter().map(Prop::get).collect::<Vec<_>>());
        if fixed {
            let (prefix, links) = words();
            el.child(paragraph(&prefix, &links))
        } else {
            el.child(gui::component::dynamic_view(words, move |(prefix, links)| {
                paragraph(prefix, links)
            }))
        }
    }
}

impl Fluent for FieldDescription {}

impl Styled for FieldDescription {
    fn style_and_bindings(&mut self) -> (&mut Style, Option<&mut gui::value::Bindings>) {
        self.el.style_and_bindings()
    }
}

impl IntoFieldChild for FieldDescription {
    fn into_field_child(self) -> FieldChild {
        FieldChild(Kind::Description(self.into_div()))
    }
}

/// A field's label.
#[must_use]
pub fn field_label<M>(name: impl gui::value::IntoValue<String, M>) -> Div {
    label(name).named("field-label").display(Display::Flex).gap(8.0)
}

/// A label that is a card around a whole `field` (a choice card):
/// bordered, the field padded inside, tinted when its choice is `checked`.
#[must_use]
pub fn field_label_card<M>(field: FieldStack, checked: impl gui::value::IntoValue<bool, M>) -> Div {
    let checked = crate::form::Prop(checked.into_value());
    let border = checked.clone();
    let t = crate::use_theme();
    let design = crate::design::use_design();
    div()
        .named("field-label")
        .display(Display::Flex)
        .width(pct(100.0))
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .text_size(move || t.text(design.text().label).size)
        .line_height(LineHeight::Relative(1.375))
        .font_weight(500)
        .radius(move || t.corner(design.choice_card().corner))
        .border(1.0)
        .border_color(move || {
            if border.get() {
                t.ink(design.choice_card().checked_border)
            } else {
                t.colors().border
            }
        })
        .background(move || checked.get().then(|| t.ink(design.choice_card().checked_fill)))
        .child(field.padding(move || design.choice_card().padding))
}

/// A title inside a [`field_content`], for a label that is not a `<label>`.
#[must_use]
pub fn field_title<M>(title: impl IntoValue<String, M>) -> Div {
    let design = crate::use_design();
    let t = use_theme();
    let title = Prop(title.into_value());
    div()
        .named("field-title")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .provide_content(t.bind_text(move || design.field_layout().title))
        .child(gui::text_bound(move || title.get()))
}

/// A rule between fields, with optional words on it ("Or continue with").
#[must_use]
pub fn field_separator<M>(content: impl IntoValue<Option<String>, M>) -> Div {
    let t = use_theme();
    let design = crate::use_design();
    let content = Prop(content.into_value());
    let label = move |words: gui::Text| {
        div()
            .named("field-separator-content")
            .background(move || t.colors().background)
            .text_color(move || t.colors().muted_foreground)
            .position(Position::Relative)
            .padding_x(8.0)
            .child(words)
    };
    let words = match content.0 {
        gui::value::Value::Fixed(value) => value.map(|s| label(text(s))).into_element(),
        gui::value::Value::Bound(read) => {
            let present = read.clone();
            gui::component::show(
                move || present().is_some(),
                move || {
                    let read = read.clone();
                    label(gui::text_bound(move || read().unwrap_or_default()))
                },
            )
            .into_element()
        }
    };
    // A flex row centres the words as shadcn's `mx-auto block w-fit` does.
    div()
        .named("field-separator")
        .position(Position::Relative)
        .display(Display::Flex)
        .justify_content(Justify::Center)
        .margin_y(-8.0)
        .height(20.0)
        .text_size(move || t.text(design.text().body).size)
        .line_height(move || t.text(design.text().body).line_height)
        .child(
            separator(Orientation::Horizontal)
                .position(Position::Absolute)
                .left(0.0)
                .right(0.0)
                .top(gui::Length::Fraction(0.5)),
        )
        .child(words)
}

/// The errors of a field, each once: one as a line, several as a list;
/// nothing when there are none.
#[must_use]
pub fn field_error<M>(errors: impl IntoValue<Vec<String>, M>) -> FieldError {
    FieldError(Prop(errors.into_value()))
}

/// Supplies validation messages for the field’s error region.
pub struct FieldError(Prop<Vec<String>>);

impl IntoFieldChild for FieldError {
    fn into_field_child(self) -> FieldChild {
        FieldChild(Kind::Errors(self.0))
    }
}

impl FieldError {
    /// Place an error list outside a field, without adding a box for an empty list.
    pub fn into_element(self) -> Element {
        match self.0.0 {
            gui::value::Value::Fixed(errors) => error_list(errors).into_element(),
            gui::value::Value::Bound(read) => {
                gui::component::dynamic_view(move || read(), |errors| error_list(errors.clone())).into_element()
            }
        }
    }
}

fn error_list(errors: Vec<String>) -> Option<Div> {
    let mut unique: Vec<String> = Vec::new();
    for e in errors {
        if !e.is_empty() && !unique.contains(&e) {
            unique.push(e);
        }
    }
    let t = crate::use_theme();
    let design = crate::use_design();
    let root = div()
        .named("field-error")
        .text_color(move || t.color(crate::theme::ColorRole::Destructive))
        .text_size(move || t.text(design.text().body).size)
        .line_height(move || t.text(design.text().body).line_height)
        .font_weight(400);
    match unique.as_slice() {
        [] => None,
        [one] => Some(root.child(text(one.clone()))),
        _ => Some(
            root.child(
                div()
                    .margin_left(16.0)
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(4.0)
                    .children(
                        unique
                            .into_iter()
                            .map(|e| div().display(Display::Flex).gap(8.0).child(text("•")).child(text(e))),
                    ),
            ),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mounted_field_legend_resolves_the_live_preset_and_variant() -> Result<(), gui::ScenarioError> {
        use gui::layout::Content;
        use gui::style::TextCase;

        let original = "Email Addresses";
        let variant = gui::Signal::new(Some(FieldLegendVariant::Label));
        let mut scene = gui::Scenario::measuring(
            move || field_set().child(field_legend(original, move || variant.get())),
            240,
            160,
            1.0,
        )?;
        scene.settle()?;
        let sample = |scene: &gui::Scenario| {
            scene
                .last()
                .nodes
                .iter()
                .find_map(|node| match &node.content {
                    Content::Text { content, text, .. } if content.as_ref() == original => {
                        Some((node.id, (text.size, text.line_height, text.weight, text.case)))
                    }
                    _ => None,
                })
                .expect("legend with its original source")
        };
        let (mounted, _) = sample(&scene);
        let counts = gui::component::stats();
        let label = Some(FieldLegendVariant::Label);
        let legend = Some(FieldLegendVariant::Legend);
        for (preset, variant_value, expected) in [
            (crate::VEGA, label, (14.0, 20.0, 500, TextCase::None)),
            (crate::design::SERA, label, (12.0, 16.0, 600, TextCase::Upper)),
            (crate::design::MIRA, label, (12.0, 19.5, 500, TextCase::None)),
            (crate::VEGA, label, (14.0, 20.0, 500, TextCase::None)),
            (crate::VEGA, legend, (16.0, 24.0, 500, TextCase::None)),
            (crate::VEGA, None, (16.0, 24.0, 500, TextCase::None)),
            (crate::VEGA, label, (14.0, 20.0, 500, TextCase::None)),
        ] {
            scene.act(preset.name, || {
                crate::use_design().set(preset);
                variant.set(variant_value);
            });
            scene.settle()?;
            assert_eq!(sample(&scene), (mounted, expected));
            assert_eq!(gui::component::stats(), counts);
        }
        Ok(())
    }

    #[test]
    fn field_label_keeps_the_label_roles_line_height() {
        let mut scene = gui::Scenario::measuring(
            || {
                div()
                    .child(label("Account").named("role-label"))
                    .child(field_label("Account"))
                    .into_element()
            },
            200,
            100,
            1.0,
        )
        .expect("field label scene");
        let design = crate::use_design();
        let mut snug = crate::design::NOVA;
        snug.text.label.leading = crate::design::Leading::Snug;
        for preset in [crate::VEGA, snug] {
            scene.act("set label role", || design.set(preset));
            scene.settle().expect("label layout");
            let height = |name| {
                scene
                    .last()
                    .nodes
                    .iter()
                    .find(|n| n.name == Some(name))
                    .expect("label")
                    .bounds(gui::inspect::OUTSIDE)
                    .height
            };
            assert_eq!(height("field-label"), height("role-label"));
        }
    }

    #[test]
    fn legend_description_margin_follows_its_visible_sibling_position() {
        let messages = gui::Signal::new(Vec::<String>::new());
        let mut scene = gui::Scenario::measuring(
            move || {
                field_set()
                    .child(field_legend("Profile", None))
                    .child(field_description("Account details"))
                    .child(div().height(8.0))
                    .child(field_error(move || messages.get()))
                    .into_element()
            },
            240,
            160,
            1.0,
        )
        .expect("fieldset scene");
        let design = crate::use_design();
        scene.act("nova", || design.set(crate::design::NOVA));
        for (errors, expected) in [(vec![], 2.0), (vec!["Required".to_owned()], 0.0), (vec![], 2.0)] {
            scene.act("change visible siblings", || messages.set(errors));
            scene.settle().expect("fieldset layout");
            let bounds = |name| {
                scene
                    .last()
                    .nodes
                    .iter()
                    .find(|n| n.name == Some(name))
                    .expect("field part")
                    .bounds(gui::inspect::OUTSIDE)
            };
            let legend = bounds("field-legend");
            assert_eq!(bounds("field-description").y - (legend.y + legend.height), expected);
        }
    }

    #[test]
    fn style_switch_updates_legend_spacing_with_an_app_supplied_gap() {
        let mut scene = gui::Scenario::measuring(
            || {
                field_set()
                    .gap(30.0)
                    .child(field_legend("Account", None))
                    .child(div().named("first").height(10.0))
                    .child(div().named("second").height(10.0))
                    .into_element()
            },
            200,
            160,
            1.0,
        )
        .expect("fieldset scene");
        let design = crate::use_design();
        for (preset, margin) in [(crate::VEGA, 12.0), (crate::design::NOVA, 6.0)] {
            scene.act(preset.name, || design.set(preset));
            scene.settle().expect("fieldset layout");
            let bounds = |name| {
                scene
                    .last()
                    .nodes
                    .iter()
                    .find(|n| n.name == Some(name))
                    .expect("field part")
                    .bounds(gui::inspect::OUTSIDE)
            };
            let legend = bounds("field-legend");
            let first = bounds("first");
            assert_eq!(first.y - (legend.y + legend.height), margin);
            assert_eq!(bounds("second").y - (first.y + first.height), 30.0);
        }
    }
}
