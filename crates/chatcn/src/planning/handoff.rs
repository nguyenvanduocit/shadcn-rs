//! Handoff: the marker between two agents in a transcript, with the reason in plain words so nobody wonders why
//! the voice changed. "Research agent handed off to Coding agent: needs a code change", a hairline, and what
//! travelled with it set small at the end. A pending handoff reads "Handing off to Coding agent" and shimmers.
//!
//! It is a `note` that reads as one sentence; the hairline is decorative.

use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Div, Role, div, icon, span, text_bound, text_spans};
use shadcn::ShimmerExt;

use crate::motion;
use crate::planning::glyphs;
use crate::theme::use_chatcn;

/// Whether the handoff happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum HandoffStatus {
    /// Under way: "Handing off to …", shimmering.
    Pending,
    /// Happened: "… handed off to …".
    #[default]
    Done,
}

/// What a handoff shows.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct HandoffProps {
    /// The agent handing off.
    pub from: String,
    /// The agent taking over.
    pub to: String,
    /// A few words after a colon.
    pub reason: Option<String>,
    /// What travelled with it, set small at the end.
    pub context: Option<String>,
    /// Pending or done.
    pub status: HandoffStatus,
}

impl HandoffProps {
    setters!(
        from: String,
        to: String,
        reason: Option<String>,
        context: Option<String>,
        status: HandoffStatus,
    );

    /// `from` handing off to `to`.
    #[must_use]
    pub fn new(from: impl Into<String>, to: impl Into<String>) -> Self {
        Self {
            from: from.into(),
            to: to.into(),
            ..Self::default()
        }
    }

    /// The sentence a reader hears.
    #[must_use]
    pub fn sentence(&self) -> String {
        let mut s = match self.status {
            HandoffStatus::Pending => format!("Handing off to {}", self.to),
            HandoffStatus::Done => format!("{} handed off to {}", self.from, self.to),
        };
        if let Some(r) = &self.reason {
            s.push_str(": ");
            s.push_str(r);
        }
        if let Some(c) = &self.context {
            s.push_str(". ");
            s.push_str(c);
        }
        s
    }
}

/// A handoff showing `props` (a value, or a closure). A leaf: it renders into its caller.
#[must_use]
pub fn handoff<M>(props: impl IntoValue<HandoffProps, M>) -> Div {
    let c = use_chatcn();
    let props: Value<HandoffProps> = props.into_value();
    let (said, line, ctx, has_ctx, pending) = (props.clone(), props.clone(), props.clone(), props.clone(), props);
    let pending = move || crate::read(&pending).status == HandoffStatus::Pending;
    let make = move |shimmer: bool| {
        let line = line.clone();
        let t = text_spans(move || {
            let p = crate::read(&line);
            let t = c.get();
            let name = |s: &str| span(s.to_owned()).font_weight(500).text_color(t.fg);
            let quiet = |s: String| span(s).text_color(t.fg_muted);
            let mut spans = match p.status {
                HandoffStatus::Pending => vec![quiet("Handing off to ".to_owned()), name(&p.to)],
                HandoffStatus::Done => vec![name(&p.from), quiet(" handed off to ".to_owned()), name(&p.to)],
            };
            if let Some(r) = &p.reason {
                spans.push(quiet(format!(": {r}")));
            }
            spans
        })
        .named("handoff-sentence")
        .nowrap(true)
        .truncate(true);
        // The shimmer is motion: under reduced motion a pending handoff reads static.
        if shimmer && !motion::reduced() {
            t.shimmer(motion::shimmer())
        } else {
            t
        }
    };
    let plain = make.clone();
    let sentence = div()
        .flex_shrink(1.0)
        .min_width(0.0)
        .display(Display::Flex)
        .child(show(pending, move || make(true)).or_else(move || plain(false)));
    div()
        .named("handoff")
        .role(Role::Note)
        .aria_label(move || Some(crate::read(&said).sentence()))
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(10.0)
        .min_height(34.0)
        .padding_x(8.0)
        .text_size(13.0)
        .child(
            icon(glyphs::arrow_right_left())
                .size(14.0)
                .flex_shrink(0.0)
                .text_color(move || c.get().fg_subtle),
        )
        .child(sentence)
        .child(
            div()
                .named("handoff-rule")
                .aria_hidden(true)
                .flex_grow(1.0)
                .min_width(16.0)
                .height(1.0)
                .background(move || c.get().border),
        )
        .child(
            text_bound(move || crate::read(&ctx).context.unwrap_or_default())
                .named("handoff-context")
                .aria_hidden(true)
                .text_size(12.0)
                .nowrap(true)
                .flex_shrink(0.0)
                .invisible(move || crate::read(&has_ctx).context.is_none())
                .text_color(move || c.get().fg_subtle),
        )
}
