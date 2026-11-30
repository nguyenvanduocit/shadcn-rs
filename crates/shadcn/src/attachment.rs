//! Attachment (`ui/attachment`): a file shown as a card, its media, name,
//! details and actions, in three sizes, two orientations and five states.
//!
//! Vue's `group-data-[…]/attachment` selectors become [`AttachmentProps`]:
//! every part takes the attachment's props so it styles itself as its root does.

use gui::prelude::*;
use gui::{Div, Icon, IconElement, Image, ImageSource, Text, div, icon, image, text};

use crate::button::{ButtonSize, ButtonVariant, button};
use crate::theme::{ColorRole, use_theme};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum AttachmentSize {
    #[default]
    Default,
    Sm,
    Xs,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum AttachmentOrientation {
    #[default]
    Horizontal,
    Vertical,
}

/// Where the file is in its upload.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum AttachmentState {
    /// Picked, not sent yet: a dashed border.
    Idle,
    Uploading,
    Processing,
    Error,
    #[default]
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum AttachmentMediaVariant {
    #[default]
    Icon,
    Image,
}

/// What an attachment's parts read from it (Vue's `data-size`, `data-orientation`, `data-state`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct AttachmentProps {
    pub size: AttachmentSize,
    pub orientation: AttachmentOrientation,
    pub state: AttachmentState,
}

/// Which parts an attachment holds: Vue's `has-data-[slot=…]` selectors,
/// which set the card's padding and a vertical card's width.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct AttachmentSlots {
    /// It holds an [`attachment_media`]: even padding all round.
    pub media: bool,
    /// It holds an [`attachment_content`]: wider side padding, a wider vertical card.
    pub content: bool,
}

/// The attachment's actions can only be added through its actions row.
pub struct AttachmentActions;

/// A file card. Its media and content determine its padding and width.
#[must_use]
pub struct Attachment {
    props: AttachmentProps,
    slots: AttachmentSlots,
    children: Vec<gui::Element>,
    trigger: bool,
}

pub fn attachment(props: AttachmentProps) -> Attachment {
    Attachment {
        props,
        slots: AttachmentSlots {
            media: false,
            content: false,
        },
        children: Vec::new(),
        trigger: false,
    }
}

impl Attachment {
    pub fn media(mut self, variant: AttachmentMediaVariant, content: impl IntoElement) -> Self {
        self.slots.media = true;
        self.children
            .push(attachment_media(self.props, variant).child(content).into_element());
        self
    }

    pub fn icon(self, icon: Icon) -> Self {
        let glyph = attachment_icon(self.props, icon);
        self.media(AttachmentMediaVariant::Icon, glyph)
    }

    pub fn image(self, source: Option<ImageSource>) -> Self {
        self.media(AttachmentMediaVariant::Image, source.map(attachment_image))
    }

    /// The file name and optional details share one content column.
    pub fn content(mut self, title: impl Into<String>, description: Option<&str>) -> Self {
        self.slots.content = true;
        self.children.push(
            attachment_content(self.props)
                .child(attachment_title(title))
                .child(description.map(|s| attachment_description(self.props, s)))
                .into_element(),
        );
        self
    }

    pub fn actions(
        mut self,
        fill: impl for<'s> FnOnce(
            crate::base_parts::Parts<'s, AttachmentActions>,
        ) -> crate::base_parts::Parts<'s, AttachmentActions>,
    ) -> Self {
        self.children
            .push(crate::base_parts::build(attachment_actions(self.props), AttachmentActions, fill).into_element());
        self
    }

    pub fn build(self) -> Div {
        attachment_root(self.props, self.slots)
            .when(self.trigger, trigger_node)
            .children(self.children)
    }
}

impl crate::base_parts::Parts<'_, AttachmentActions> {
    pub fn action(self, icon: Icon) -> Self {
        self.child(attachment_action(icon))
    }

    pub fn action_with(
        self,
        icon: Icon,
        fill: impl for<'s> FnOnce(
            crate::base_parts::Parts<'s, crate::base_parts::Content>,
        ) -> crate::base_parts::Parts<'s, crate::base_parts::Content>,
    ) -> Self {
        self.child(crate::base_parts::build(
            attachment_action(icon),
            crate::base_parts::Content,
            fill,
        ))
    }
}

/// The attachment card; its children are [`attachment_media`],
/// [`attachment_content`] and [`attachment_actions`], as `slots` says.
#[must_use]
fn attachment_root(p: AttachmentProps, slots: AttachmentSlots) -> Div {
    let t = use_theme();
    let d = div()
        .named("attachment")
        .transition(Properties::COLORS)
        .position(Position::Relative)
        .display(Display::Flex)
        .inline(true)
        .flex_wrap(true)
        .max_width(pct(100.0))
        .min_width(0.0)
        .flex_shrink(0.0)
        .radius(14.0)
        .border(1.0)
        .border_color(move || match p.state {
            AttachmentState::Error => t.color(ColorRole::Destructive).opacity(0.3),
            _ => t.color(ColorRole::Border),
        })
        .background(move || t.color(ColorRole::Card))
        .text_color(move || t.color(ColorRole::CardForeground));
    // (gap, padding with media, side and top padding with content only)
    let (gap, even, (x, y)) = match p.size {
        AttachmentSize::Default => (8.0, 8.0, (10.0, 8.0)),
        AttachmentSize::Sm => (10.0, 6.0, (8.0, 6.0)),
        AttachmentSize::Xs => (6.0, 4.0, (6.0, 4.0)),
    };
    let d = match p.size {
        AttachmentSize::Default => d.text_size(14.0).line_height(20.0),
        AttachmentSize::Sm => d.text_size(12.0).line_height(16.0),
        AttachmentSize::Xs => d.text_size(12.0).line_height(16.0).radius(10.0),
    }
    .gap(gap);
    // Vue's media rule sorts after its content rule, so media wins.
    let d = match (slots.media, slots.content) {
        (true, _) => d.padding(even),
        (false, true) => d.padding_x(x).padding_y(y),
        (false, false) => d,
    };
    match p.orientation {
        AttachmentOrientation::Horizontal => d.min_width(160.0).align_items(Align::Center),
        AttachmentOrientation::Vertical => d
            .width(if slots.content { 120.0 } else { 96.0 })
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column),
    }
}

/// The square that holds the file's icon, spinner or preview image.
#[must_use]
fn attachment_media(p: AttachmentProps, variant: AttachmentMediaVariant) -> Div {
    let t = use_theme();
    let error = p.state == AttachmentState::Error;
    let d = div()
        .named("attachment-media")
        .position(Position::Relative)
        .display(Display::Flex)
        .aspect_ratio(1.0)
        .flex_shrink(0.0)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .overflow(Overflow::Hidden)
        .radius(10.0)
        .background(move || {
            if error {
                t.color(ColorRole::Destructive).opacity(0.1)
            } else {
                t.color(ColorRole::Muted)
            }
        })
        .text_color(move || {
            t.color(if error {
                ColorRole::Destructive
            } else {
                ColorRole::Foreground
            })
        });
    let d = match p.size {
        AttachmentSize::Default => d.width(40.0),
        AttachmentSize::Sm => d.width(32.0),
        AttachmentSize::Xs => d.width(28.0).radius(8.0),
    };
    let d = d.when(p.orientation == AttachmentOrientation::Vertical, |e| {
        e.width(pct(100.0))
    });
    let settled = matches!(p.state, AttachmentState::Idle | AttachmentState::Done);
    d.when(variant == AttachmentMediaVariant::Image && !settled, |d| d.opacity(0.6))
}

/// An icon at the size the media gives it (`size-4`, `size-3.5` when extra
/// small, `size-6` when vertical).
#[must_use]
fn attachment_icon(p: AttachmentProps, which: Icon) -> IconElement {
    let size = match (p.orientation, p.size) {
        (AttachmentOrientation::Vertical, _) => 24.0,
        (AttachmentOrientation::Horizontal, AttachmentSize::Xs) => 14.0,
        (AttachmentOrientation::Horizontal, _) => 16.0,
    };
    icon(which).size(size)
}

/// A preview filling the media square.
#[must_use]
fn attachment_image(source: ImageSource) -> Image {
    image(source).width(pct(100.0)).aspect_ratio(1.0)
}

/// The name and details column.
#[must_use]
fn attachment_content(p: AttachmentProps) -> Div {
    div()
        .named("attachment-content")
        .line_height(LineHeight::Relative(1.25))
        .max_width(pct(100.0))
        .min_width(0.0)
        .flex(Flex::grow(1.0))
        .when(p.orientation == AttachmentOrientation::Vertical, |d| d.padding_x(4.0))
}

/// The file name, cut to one line.
#[must_use]
fn attachment_title(title: impl Into<String>) -> Text {
    text(title)
        .named("attachment-title")
        .font_weight(500)
        .max_width(pct(100.0))
        .truncate(true)
        .nowrap(true)
        .overflow_x(Overflow::Hidden)
        .min_width(0.0)
}

/// Size, type or progress under the name; red when the upload failed.
#[must_use]
fn attachment_description(p: AttachmentProps, description: impl Into<String>) -> Text {
    let t = use_theme();
    text(description)
        .named("attachment-description")
        .margin_top(2.0)
        .text_size(12.0)
        .line_height(16.0)
        .max_width(pct(100.0))
        .truncate(true)
        .nowrap(true)
        .overflow_x(Overflow::Hidden)
        .min_width(0.0)
        .text_color(move || {
            if p.state == AttachmentState::Error {
                t.color(ColorRole::Destructive).opacity(0.8)
            } else {
                t.color(ColorRole::MutedForeground)
            }
        })
}

/// The row of [`attachment_action`] buttons; on a vertical attachment it
/// floats over the media's top-right corner.
#[must_use]
fn attachment_actions(p: AttachmentProps) -> Div {
    let d = div()
        .named("attachment-actions")
        .position(Position::Relative)
        .display(Display::Flex)
        .flex_shrink(0.0)
        .align_items(Align::Center);
    match p.orientation {
        AttachmentOrientation::Horizontal => d,
        AttachmentOrientation::Vertical => d.position(Position::Absolute).top(12.0).right(12.0).gap(4.0),
    }
}

/// A ghost icon button (remove, retry, cancel) showing `which` at `size-3`;
/// give it an `.on_click`.
#[must_use]
fn attachment_action(which: Icon) -> Div {
    button(ButtonVariant::Ghost, ButtonSize::IconXs)
        .named("attachment-action")
        .child(icon(which).size(12.0))
        .into_div()
}

/// Makes the whole attachment pressable (open, preview). Vue lays a
/// transparent button over the card because HTML cannot nest buttons; here
/// the card takes the press itself, and the [`attachment_action`] buttons
/// inside keep theirs, as the innermost handler wins.
pub fn attachment_trigger(props: AttachmentProps) -> Attachment {
    Attachment {
        trigger: true,
        ..attachment(props)
    }
}

fn trigger_node(root: Div) -> Div {
    let t = use_theme();
    root.focusable().cursor(Cursor::Pointer).with_interaction(|d, i| {
        d.ring(move || {
            i.focus_visible()
                .then(|| Ring::new(1.0, t.color(ColorRole::Ring).opacity(0.5)))
        })
        .background(move || {
            if i.hovered() {
                t.color(ColorRole::Muted).opacity(0.5)
            } else {
                t.color(ColorRole::Card)
            }
        })
    })
}

/// A row of attachments that scrolls sideways when it overflows, its
/// clipped ends faded and no scrollbar drawn.
#[must_use]
pub fn attachment_group() -> Div {
    div()
        .named("attachment-group")
        .display(Display::Flex)
        .gap(12.0)
        .padding_y(4.0)
        .min_width(0.0)
        .overflow_x(Overflow::Scroll)
        .overflow_y(Overflow::Hidden)
        .mask(ScrollFade {
            axis: Axis::Horizontal,
            start: true,
            end: true,
            size: None,
        })
        .scrollbar_hidden(true)
}
