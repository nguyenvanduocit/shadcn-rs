//! Attachment (`ui/attachment`): a file shown as a card, its media, name,
//! details and actions, in three sizes, two orientations and five states.
//!
//! Vue's `group-data-[…]/attachment` selectors become [`AttachmentProps`]:
//! every part takes the attachment's props so it styles itself as its root does.

use gui::prelude::*;
use gui::{Div, Icon, Image, ImageSource, Text, div, icon, image, text};

use crate::button::{ButtonSize, ButtonVariant, button};
use crate::theme::{ColorRole, use_theme};

/// Selects the dimensions used to lay out the attachment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum AttachmentSize {
    /// Pairs 14 px text with a 40 px media slot.
    #[default]
    Default,
    /// Pairs 12 px text with a 32 px media slot.
    Sm,
    /// Pairs 12 px text with a compact 28 px media slot.
    Xs,
}

/// Chooses a row or column layout for the file preview and details.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum AttachmentOrientation {
    /// Uses the horizontal axis for layout.
    #[default]
    Horizontal,
    /// Uses the vertical axis for layout.
    Vertical,
}

/// Where the file is in its upload.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum AttachmentState {
    /// Picked, not sent yet: a dashed border.
    Idle,
    /// Shows that file transfer is in progress.
    Uploading,
    /// Shows that the transferred file is being processed.
    Processing,
    /// Indicates that the operation failed.
    Error,
    /// Shows the completed attachment.
    #[default]
    Done,
}

/// Selects the visual treatment applied to the attachment media.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum AttachmentMediaVariant {
    /// Displays a glyph in the media slot.
    #[default]
    Icon,
    /// Displays an image preview in the media slot.
    Image,
}

/// What an attachment's parts read from it (Vue's `data-size`, `data-orientation`, `data-state`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct AttachmentProps {
    /// Size used to lay out the attachment.
    pub size: AttachmentSize,
    /// Axis used to lay out the attachment.
    pub orientation: AttachmentOrientation,
    /// Upload lifecycle state presented by the attachment.
    pub state: AttachmentState,
}

impl AttachmentProps {
    setters!(const
        size: AttachmentSize,
        orientation: AttachmentOrientation,
        state: AttachmentState,
    );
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
#[non_exhaustive]
pub struct AttachmentActions;

/// A file card. Its media and content determine its padding and width.
#[must_use]
pub struct Attachment {
    props: AttachmentProps,
    slots: AttachmentSlots,
    children: Vec<gui::Element>,
    trigger: bool,
}

/// Starts a file preview with the supplied size, orientation and upload state.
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
    /// Adds the supplied preview in the chosen icon or image frame.
    pub fn media(mut self, variant: AttachmentMediaVariant, content: impl IntoElement) -> Self {
        self.slots.media = true;
        let content = content.into_element();
        let content = if self.props.orientation == AttachmentOrientation::Vertical && content.name() == Some("spinner")
        {
            content.restyle(|style| style.size(24.0))
        } else {
            content
        };
        self.children
            .push(attachment_media(self.props, variant).child(content).into_element());
        self
    }

    /// Adds the glyph in an icon media slot.
    pub fn icon(self, icon: Icon) -> Self {
        self.media(AttachmentMediaVariant::Icon, gui::icon(icon))
    }

    /// Places the supplied image source in the preview slot.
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

    /// Groups the supplied controls in the file preview’s action area.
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

    /// Collects the configured slots and children into the styled root.
    pub fn build(self) -> Div {
        attachment_root(self.props, self.slots)
            .when(self.trigger, trigger_node)
            .children(self.children)
    }
}

impl crate::base_parts::Parts<'_, AttachmentActions> {
    /// Appends an icon button to the file’s action area.
    pub fn action(self, icon: Icon) -> Self {
        self.child(attachment_action(icon))
    }

    /// Appends an icon action and lets the caller configure its contents and handler.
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
    let (t, design) = (use_theme(), crate::use_design());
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
        .radius(move || t.corner(design.attachment().corner))
        .border(1.0)
        .border_color(move || match p.state {
            AttachmentState::Error => t.color(ColorRole::Destructive).opacity(0.3),
            _ => t.color(ColorRole::Border),
        })
        .background(move || t.color(ColorRole::Card));
    let insets = move || {
        let insets = design.attachment().insets;
        match p.size {
            AttachmentSize::Default => insets.default_size,
            AttachmentSize::Sm => insets.sm,
            AttachmentSize::Xs => insets.xs,
        }
    };
    let d = match p.size {
        AttachmentSize::Default => d.provide_content(t.bind_text(move || design.text().body)).gap(8.0),
        AttachmentSize::Sm => d.text_size(12.0).line_height(16.0).gap(10.0),
        AttachmentSize::Xs => d
            .text_size(12.0)
            .line_height(16.0)
            .gap(6.0)
            .radius(move || t.corner(design.attachment().media_corner)),
    };
    let d = d.text_color(move || t.color(ColorRole::CardForeground));
    // Vue's media rule sorts after its content rule, so media wins.
    let d = match (slots.media, slots.content) {
        (true, _) => d.padding(insets),
        // All eight sheets give content-only cards half a spacing step more on each side.
        (false, true) => d.padding_x(move || insets() + 2.0).padding_y(insets),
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
    let design = crate::use_design();
    let error = p.state == AttachmentState::Error;
    let d = div()
        .named("attachment-media")
        .icon_size(match (p.orientation, p.size) {
            (AttachmentOrientation::Vertical, _) => 24.0,
            (AttachmentOrientation::Horizontal, AttachmentSize::Xs) => 14.0,
            (AttachmentOrientation::Horizontal, _) => 16.0,
        })
        .position(Position::Relative)
        .display(Display::Flex)
        .aspect_ratio(1.0)
        .flex_shrink(0.0)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .overflow(Overflow::Hidden)
        .radius(move || t.corner(design.attachment().media_corner))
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
        AttachmentSize::Xs => d
            .width(28.0)
            .radius(move || t.corner(design.attachment().media_corner.down())),
    };
    let d = d.when(p.orientation == AttachmentOrientation::Vertical, |e| {
        e.width(pct(100.0))
    });
    let settled = matches!(p.state, AttachmentState::Idle | AttachmentState::Done);
    d.when(variant == AttachmentMediaVariant::Image && !settled, |d| d.opacity(0.6))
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
/// the card takes the press itself, and the buttons added through [`Attachment::actions`]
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
        .mask(ScrollFade::new(Axis::Horizontal).start(true).end(true).size(None))
        .scrollbar_hidden(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vertical_media_sizes_its_spinner_and_preserves_an_explicit_icon_size() -> Result<(), gui::ScenarioError> {
        let mut scene = gui::Scenario::measuring(
            || {
                gui::column(|lay| {
                    for orientation in [AttachmentOrientation::Horizontal, AttachmentOrientation::Vertical] {
                        let props = AttachmentProps::default()
                            .orientation(orientation)
                            .size(AttachmentSize::Xs);
                        lay.hug(
                            attachment(props)
                                .media(AttachmentMediaVariant::Icon, crate::spinner())
                                .build(),
                        );
                        lay.hug(
                            attachment(props)
                                .media(
                                    AttachmentMediaVariant::Icon,
                                    icon(Icon::Search).named("custom").size(20.0),
                                )
                                .build(),
                        );
                    }
                })
                .into_element()
            },
            240,
            520,
            1.0,
        )?;
        scene.settle()?;
        let widths = |name| {
            scene
                .last()
                .nodes
                .iter()
                .filter(|n| n.name == Some(name))
                .map(|n| n.bounds(gui::inspect::OUTSIDE).width)
                .collect::<Vec<_>>()
        };
        assert_eq!(widths("spinner"), [16.0, 24.0]);
        assert_eq!(widths("custom"), [20.0, 20.0]);
        Ok(())
    }
}
