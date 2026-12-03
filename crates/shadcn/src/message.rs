//! Message (`ui/message`): one turn in a chat: an avatar beside a column of
//! header, bubbles and footer, on either side of the thread.
//!
//! Vue's `group-data-[align]/message` and `group-has-[…]/message` selectors
//! become [`MessageProps`], which every part takes.

use gui::prelude::*;
use gui::{Div, div};

use crate::base_parts::{Content, Parts, build};
use crate::bubble::{BubbleAlign, BubbleVariant};
use crate::theme::{ColorRole, use_theme};

/// The alignment, footer spacing and bubble style shared by a message's parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct MessageProps {
    /// The sender's side: [`BubbleAlign::End`] for the user's own turns.
    pub align: BubbleAlign,
    /// Whether the message has a message footer: the avatar then lines
    /// up with the last bubble rather than the footer.
    pub footer: bool,
    /// The variant of its bubbles: header and footer drop their inset beside
    /// a frameless [`BubbleVariant::Ghost`].
    pub bubble: BubbleVariant,
}

impl MessageProps {
    setters!(const
        align: BubbleAlign,
        footer: bool,
        bubble: BubbleVariant,
    );
}

/// Build a turn with the parts that inherit its alignment and bubble style.
///
/// ```compile_fail
/// shadcn::message(Default::default(), |root| root.content(|body| {
///     gui::div().child(body)
/// }));
/// ```
#[must_use]
pub fn message(p: MessageProps, body: impl for<'s> FnOnce(Parts<'s, MessageProps>) -> Parts<'s, MessageProps>) -> Div {
    let design = crate::use_design();
    let theme = use_theme();
    let d = div()
        .named("message")
        .position(Position::Relative)
        .width(pct(100.0))
        .min_width(0.0)
        .gap(move || design.message().gap)
        .provide_content(theme.bind_text(move || design.text().body));
    let root = match p.align {
        BubbleAlign::Start => d.display(Display::Flex),
        BubbleAlign::End => d.display(Display::Flex).flex_direction(FlexDirection::RowReverse),
    };
    build(root, p, body)
}

/// The content column of a message. Its header and footer inherit the message's style.
pub struct MessageContent(MessageProps);

impl Parts<'_, MessageProps> {
    /// Places the supplied avatar content using the message’s alignment.
    pub fn avatar(self, fill: impl for<'s> FnOnce(Parts<'s, Content>) -> Parts<'s, Content>) -> Self {
        let avatar = avatar_node(self.kind);
        self.child(build(avatar, Content, fill))
    }

    /// Places the supplied message parts in the body for this message variant.
    pub fn content(self, fill: impl for<'s> FnOnce(Parts<'s, MessageContent>) -> Parts<'s, MessageContent>) -> Self {
        let p = self.kind;
        self.child(build(content_node(p), MessageContent(p), fill))
    }
}

impl Parts<'_, MessageContent> {
    /// Places supplied metadata in the message’s header region.
    pub fn header(self, fill: impl for<'s> FnOnce(Parts<'s, Content>) -> Parts<'s, Content>) -> Self {
        let header = header_node(self.kind.0);
        self.child(build(header, Content, fill))
    }

    /// Adds the footer content below the main body.
    pub fn footer(self, fill: impl for<'s> FnOnce(Parts<'s, Content>) -> Parts<'s, Content>) -> Self {
        let footer = footer_node(self.kind.0);
        self.child(build(footer, Content, fill))
    }
}

/// The round slot an avatar sits in, at the foot of the message.
#[must_use]
fn avatar_node(p: MessageProps) -> Div {
    let t = use_theme();
    div()
        .named("message-avatar")
        .display(Display::Flex)
        .min_width(32.0)
        .flex_shrink(0.0)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .align_self(Align::End)
        .overflow(Overflow::Hidden)
        .radius(9999.0)
        .background(move || t.color(ColorRole::Muted))
        // Vue lifts it with `-translate-y-8`; a bottom margin moves a
        // bottom-aligned box the same 32px.
        .when(p.footer, |d| d.margin_bottom(32.0))
}

/// The column of header, bubbles and footer.
#[must_use]
fn content_node(p: MessageProps) -> Div {
    let design = crate::use_design();
    div()
        .named("message-content")
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .width(pct(100.0))
        .min_width(0.0)
        .gap(move || design.message().content_gap)
        .when(p.align == BubbleAlign::End, |e| e.align_items(Align::End))
}

/// The sender's name above the bubbles.
#[must_use]
fn header_node(p: MessageProps) -> Div {
    caption(p).named("message-header")
}

/// Delivery or read state under the bubbles.
#[must_use]
fn footer_node(p: MessageProps) -> Div {
    caption(p)
        .named("message-footer")
        .when(p.align == BubbleAlign::End, |e| e.justify_content(Justify::End))
}

fn caption(p: MessageProps) -> Div {
    let design = crate::use_design();
    let t = use_theme();
    div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .max_width(pct(100.0))
        .min_width(0.0)
        .when(p.bubble != BubbleVariant::Ghost, |d| {
            d.padding_x(move || design.bubble().padding[0])
        })
        .text_size(12.0)
        .line_height(16.0)
        .font_weight(500)
        .text_color(move || t.color(ColorRole::MutedForeground))
}

/// Consecutive messages, stacked.
#[must_use]
pub fn message_group(items: impl FnOnce(&mut gui::Lay<gui::layout::lay::kind::Column>)) -> Div {
    let design = crate::use_design();
    gui::column(items)
        .named("message-group")
        .gap(move || design.message().gap)
        .min_width(0.0)
}
