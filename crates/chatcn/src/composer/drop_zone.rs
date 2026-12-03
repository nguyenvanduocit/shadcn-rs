//! Drop zone: an overlay for files dragged over a region (or the whole window), that says before the drop whether
//! they will be taken, and sorts what lands by the zone's rules. Dragging is never the only way in: what a picker
//! gives goes through the same [`FileDrop`].
//!
//! The overlay is decorative (hidden from the reader); results are the caller's to announce.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Div, Element, Icon, div, icon, text_bound};

use super::files::{ComposerFile, FileDrop, FileRejection, FileRules, FileSource, RejectReason, call};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// What the overlay shows.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum DropState {
    /// Nothing is dragged: hidden.
    #[default]
    Idle,
    /// `n` files are dragged and all would be taken.
    Accept(usize),
    /// What is dragged would be refused, and why (`n` dragged).
    Reject(RejectReason, usize),
}

/// The overlay's words.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct DropZoneLabels {
    /// The label while files would be taken; `{n}` is the count when more than one.
    pub label: String,
    /// The line under it; empty takes the rules in words.
    pub hint: String,
    /// The label while files would be refused; empty takes the reason in words.
    pub reject_label: String,
}

impl Default for DropZoneLabels {
    fn default() -> Self {
        Self {
            label: "Drop files to attach".to_owned(),
            hint: String::new(),
            reject_label: String::new(),
        }
    }
}

impl DropZoneLabels {
    setters!(label: String, hint: String, reject_label: String);
}

/// Where the overlay sits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum DropZoneVariant {
    /// Over its region, inset by its padding.
    #[default]
    Contained,
    /// Over the whole window.
    Page,
}

/// What the drop zone takes and does.
#[derive(Clone)]
#[non_exhaustive]
pub struct DropZoneProps {
    /// Where files arrive from (the app's platform layer, a picker).
    pub drop: Option<FileDrop>,
    /// The types, size and count allowed.
    pub rules: FileRules,
    /// The words.
    pub labels: DropZoneLabels,
    /// Takes nothing and shows nothing.
    pub disabled: Value<bool>,
    /// Region or window.
    pub variant: DropZoneVariant,
    /// Hears the accepted files.
    pub on_files: Option<Callback<(Vec<ComposerFile>, FileSource)>>,
    /// Hears the refused files, each with its reason.
    pub on_reject: Option<Callback<Vec<FileRejection>>>,
}

impl Default for DropZoneProps {
    fn default() -> Self {
        Self {
            drop: None,
            rules: FileRules::default(),
            labels: DropZoneLabels::default(),
            disabled: Value::Fixed(false),
            variant: DropZoneVariant::default(),
            on_files: None,
            on_reject: None,
        }
    }
}

impl DropZoneProps {
    setters!(rules: FileRules, labels: DropZoneLabels, variant: DropZoneVariant);

    /// Set [`drop`](Self::drop).
    #[must_use]
    pub fn drop(mut self, drop: FileDrop) -> Self {
        self.drop = Some(drop);
        self
    }

    /// Set [`disabled`](Self::disabled): a value or a closure.
    #[must_use]
    pub fn disabled<M>(mut self, disabled: impl IntoValue<bool, M>) -> Self {
        self.disabled = disabled.into_value();
        self
    }

    /// Set [`on_files`](Self::on_files).
    #[must_use]
    pub fn on_files(mut self, f: impl Fn(Vec<ComposerFile>, FileSource) + 'static) -> Self {
        self.on_files = Some(Callback::new(move |(files, source)| f(files, source)));
        self
    }

    /// Set [`on_reject`](Self::on_reject).
    #[must_use]
    pub fn on_reject(mut self, f: impl Fn(Vec<FileRejection>) + 'static) -> Self {
        self.on_reject = Some(Callback::new(f));
        self
    }
}

/// The overlay alone, for a caller that keeps its own drag state: the frame shown over `state`.
#[must_use]
pub fn drop_zone_overlay(
    state: impl Fn() -> DropState + Clone + 'static,
    rules: FileRules,
    labels: DropZoneLabels,
) -> Div {
    let c = use_chatcn();
    let state = Computed::new(state);
    overlay(c, state, rules, labels, DropZoneVariant::Contained)
}

/// A region that takes dropped files: `child` with the overlay over it.
#[must_use]
pub fn drop_zone(props: DropZoneProps, child: impl IntoElement + 'static) -> Element {
    let child = child.into_element();
    once::component(move || {
        let c = use_chatcn();
        let variant = props.variant;
        let (rules, labels) = (props.rules.clone(), props.labels.clone());
        let drop = props.drop.unwrap_or_default();
        let state = wire(drop, &props);
        div()
            .named("drop-zone")
            .position(Position::Relative)
            .child(child)
            .child(overlay(c, state, rules, labels, variant))
    })
    .into_element()
}

/// The overlay for files dragged anywhere over the window: place it last in the app's root (a relative box that
/// fills the window); it covers that box.
#[must_use]
pub fn drop_zone_page(props: DropZoneProps) -> Element {
    once::component(move || {
        let c = use_chatcn();
        let (rules, labels) = (props.rules.clone(), props.labels.clone());
        let state = wire(props.drop.unwrap_or_default(), &props);
        overlay(c, state, rules, labels, DropZoneVariant::Page).named("drop-zone-page")
    })
    .into_element()
}

/// Sort what lands on `drop` by the props' rules and call the handlers; give the overlay's state.
pub(crate) fn wire(drop: FileDrop, props: &DropZoneProps) -> Computed<DropState> {
    let rules = props.rules.clone();
    let disabled = props.disabled.clone();
    let (on_files, on_reject) = (props.on_files.clone(), props.on_reject.clone());
    let off = disabled.clone();
    let landing_rules = rules.clone();
    drop.on_land(move |files, source| {
        if gui::untrack(|| crate::read(&off)) {
            return;
        }
        let (ok, refused) = landing_rules.sort(files);
        if !ok.is_empty() {
            call(on_files.as_ref(), (ok, source));
        }
        if !refused.is_empty() {
            call(on_reject.as_ref(), refused);
        }
    });
    Computed::new(move || {
        if crate::read(&disabled) {
            return DropState::Idle;
        }
        match drop.over() {
            None => DropState::Idle,
            Some(files) => match rules.verdict(&files) {
                Ok(n) => DropState::Accept(n),
                Err(reason) => DropState::Reject(reason, files.len()),
            },
        }
    })
}

/// The overlay: hidden while idle, fading in over 150 ms with its content settling from 0.98.
pub(crate) fn overlay(
    c: ChatcnHandle,
    state: Computed<DropState>,
    rules: FileRules,
    labels: DropZoneLabels,
    variant: DropZoneVariant,
) -> Div {
    let shown = move || state.with(|s| *s != DropState::Idle);
    let rejecting = move || state.with(|s| matches!(s, DropState::Reject(..)));
    let words = rules.clone();
    let say = labels.clone();
    let title = move || match state.get() {
        DropState::Reject(..) if !say.reject_label.is_empty() => say.reject_label.clone(),
        DropState::Reject(reason, _) => words.refusal(reason),
        DropState::Accept(n) if n > 1 && say.label == DropZoneLabels::default().label => {
            format!("Drop {n} files to attach")
        }
        _ => say.label.replace("{n}", ""),
    };
    let sub_rules = rules;
    let hint = move || match state.get() {
        DropState::Reject(RejectReason::Count, n) => format!("You\u{2019}re dragging {n}."),
        DropState::Reject(..) => String::new(),
        DropState::Accept(_) | DropState::Idle if !labels.hint.is_empty() => labels.hint.clone(),
        _ => sub_rules.hint(),
    };
    let hint_shown = hint.clone();
    let page = variant == DropZoneVariant::Page;
    div()
        .named("drop-zone-overlay")
        .aria_hidden(true)
        .pass_through_all(true)
        .position(Position::Absolute)
        .inset(0.0)
        .display(Display::Flex)
        .padding(move || if page { 16.0 } else { 8.0 })
        .radius(move || if page { 0.0 } else { c.get().radius.xl })
        .background(move || c.get().card.opacity(if page { 0.9 } else { 0.94 }))
        .opacity(move || if shown() { 1.0 } else { 0.0 })
        .transition(Properties::OPACITY)
        .duration_ms(motion::FAST * 1000.0)
        .child(
            div()
                .flex_grow(1.0)
                .display(Display::Flex)
                .align_items(Align::Center)
                .justify_content(Justify::Center)
                .radius(move || c.get().radius.md)
                .border(1.0)
                .border_color(move || {
                    let t = c.get();
                    if rejecting() { t.status.red.fg } else { t.border_strong }
                })
                .child(
                    div()
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .align_items(Align::Center)
                        .gap(6.0)
                        .padding_x(16.0)
                        .scale(move || if shown() { 1.0 } else { 0.98 })
                        .transition(Properties::TRANSFORM)
                        .duration_ms(motion::FAST * 1000.0)
                        .child(gui::component::dynamic_view(rejecting, move |r| glyph(c, *r)))
                        .child(
                            text_bound(title)
                                .named("drop-zone-label")
                                .text_size(14.0)
                                .font_weight(500)
                                .text_align(TextAlign::Center)
                                .text_color(move || c.get().fg),
                        )
                        .child(gui::component::show(
                            move || !hint_shown().is_empty(),
                            move || {
                                let hint = hint.clone();
                                text_bound(hint)
                                    .named("drop-zone-hint")
                                    .text_size(13.0)
                                    .tabular_nums(true)
                                    .text_color(move || c.get().fg_subtle)
                            },
                        )),
                ),
        )
}

/// Upload while files would be taken, a struck circle in red while refused: a 150 ms swap.
fn glyph(c: ChatcnHandle, rejecting: bool) -> Div {
    let el = div()
        .named(if rejecting {
            "drop-zone-reject-glyph"
        } else {
            "drop-zone-accept-glyph"
        })
        .icon_size(20.0)
        .animation(motion::swap_in(0.9))
        .text_color(move || {
            let t = c.get();
            if rejecting { t.status.red.fg } else { t.fg }
        });
    if rejecting {
        el.child(icon(crate::icons::ban()))
    } else {
        el.child(icon(Icon::Upload))
    }
}
