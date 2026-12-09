//! Two images at one scale, with a pointer- and keyboard-operated divider.
use super::image_loader::{MediaRatio, picture, unit};
use crate::{read, use_chatcn};
use gui::component::once::component;
use gui::component::{once::use_model, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Bounds, DragPhase, FocusHandle, ImageSource, NamedKey, Role, Signal, ValueRange};
use gui::{Callback, Element, div, text_bound};

/// A decoded image and its text alternative.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CompareImage {
    /// Pixels supplied by the host.
    pub src: Option<ImageSource>,
    /// Description of the image.
    pub alt: String,
}

/// Component state or visual treatment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ImageCompareOrientation {
    /// Horizontal.
    #[default]
    Horizontal,
    /// Vertical.
    Vertical,
}
/// Inputs and actions for this component.
#[non_exhaustive]
#[derive(Clone)]
pub struct ImageCompareProps {
    /// Before.
    pub before: Value<CompareImage>,
    /// After.
    pub after: Value<CompareImage>,
    /// Before label.
    pub before_label: Value<String>,
    /// After label.
    pub after_label: Value<String>,
    /// Labels.
    pub labels: Value<bool>,
    /// Position.
    pub position: Bind<f32>,
    /// On position commit.
    pub on_position_commit: Option<Callback<f32>>,
    /// Orientation.
    pub orientation: Value<ImageCompareOrientation>,
    /// Aspect ratio.
    pub aspect_ratio: Value<MediaRatio>,
    /// Disabled.
    pub disabled: Value<bool>,
}
impl Default for ImageCompareProps {
    fn default() -> Self {
        Self {
            before: Value::Fixed(CompareImage::default()),
            after: Value::Fixed(CompareImage::default()),
            before_label: Value::Fixed("Original".to_owned()),
            after_label: Value::Fixed("Edited".to_owned()),
            labels: Value::Fixed(true),
            position: Bind::default_value(50.0),
            on_position_commit: None,
            orientation: Value::Fixed(ImageCompareOrientation::Horizontal),
            aspect_ratio: Value::Fixed(MediaRatio::default()),
            disabled: Value::Fixed(false),
        }
    }
}
impl ImageCompareProps {
    setters!(position: Bind<f32>);
    /// Bind before to a value or getter.
    #[must_use]
    pub fn before<M>(mut self, value: impl IntoValue<CompareImage, M>) -> Self {
        self.before = value.into_value();
        self
    }

    /// Bind after to a value or getter.
    #[must_use]
    pub fn after<M>(mut self, value: impl IntoValue<CompareImage, M>) -> Self {
        self.after = value.into_value();
        self
    }

    /// Bind before label to a value or getter.
    #[must_use]
    pub fn before_label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.before_label = value.into_value();
        self
    }

    /// Bind after label to a value or getter.
    #[must_use]
    pub fn after_label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.after_label = value.into_value();
        self
    }

    /// Bind labels to a value or getter.
    #[must_use]
    pub fn labels<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.labels = value.into_value();
        self
    }

    /// Register the position commit handler.
    #[must_use]
    pub fn on_position_commit(mut self, f: impl Fn(f32) + 'static) -> Self {
        self.on_position_commit = Some(Callback::from(f));
        self
    }

    /// Bind orientation to a value or getter.
    #[must_use]
    pub fn orientation<M>(mut self, value: impl IntoValue<ImageCompareOrientation, M>) -> Self {
        self.orientation = value.into_value();
        self
    }

    /// Bind aspect ratio to a value or getter.
    #[must_use]
    pub fn aspect_ratio<M>(mut self, value: impl IntoValue<MediaRatio, M>) -> Self {
        self.aspect_ratio = value.into_value();
        self
    }

    /// Bind disabled to a value or getter.
    #[must_use]
    pub fn disabled<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.disabled = value.into_value();
        self
    }
}
impl ImageCompareProps {
    /// Initial position when locally owned.
    pub fn default_position(mut self, value: f32) -> Self {
        self.position = self.position.with_default(value);
        self
    }
    /// Observe position changes.
    pub fn on_position_change(mut self, action: impl Into<Callback<f32>>) -> Self {
        self.position = self.position.on_change(action);
        self
    }
}

fn percent(value: f32) -> f32 {
    unit(value / 100.0) * 100.0
}
fn at(bounds: Bounds, x: f32, y: f32, axis: ImageCompareOrientation) -> f32 {
    match axis {
        ImageCompareOrientation::Horizontal => percent((x - bounds.x) / bounds.width.max(1.0) * 100.0),
        ImageCompareOrientation::Vertical => percent((y - bounds.y) / bounds.height.max(1.0) * 100.0),
    }
}

/// Render the comparison with an accessible range and a fixed coordinate system.
pub fn image_compare(p: ImageCompareProps) -> Element {
    component(move || {
        let c = use_chatcn();
        let position = use_model(p.position.clone());
        let current = move || percent(position.get().unwrap_or(50.0));
        let dims = Signal::new((0.0_f32, 0.0_f32));
        let start = Signal::new(None::<(f32, f32, ImageCompareOrientation)>);
        let dragging = Signal::new(false);
        let glide_until = Signal::new(0_u64);
        let glide = move || {
            if !gui::environment::reduced_motion() && gui::clock::current_nanos() < glide_until.get() {
                180.0
            } else {
                0.0
            }
        };
        let keyed = Signal::new(None::<f32>);
        let focus = FocusHandle::new();
        let interaction = Interaction::new();
        let (clip, paint, a, b, l, r, gesture, click, keys, show_grip, grip, ratio) = (
            p.orientation.clone(),
            p.orientation.clone(),
            p.before.clone(),
            p.after.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
            p.disabled.clone(),
            p.clone(),
            p.aspect_ratio.clone(),
        );
        let caption = p.clone();
        let finish = p.on_position_commit.clone();
        let alternate = move || read(&paint) == ImageCompareOrientation::Vertical;
        let vertical = move || read(&clip) == ImageCompareOrientation::Vertical;
        let (before_src, after_src) = (a.clone(), b.clone());
        let commit = move |value| {
            let value = percent(value);
            position.set(value);
            if let Some(f) = &finish {
                f.call(value);
            }
        };
        let tap = commit.clone();
        let drag = commit.clone();
        let keyboard_commit = p.on_position_commit;
        let disabled = p.disabled;
        let labels = p.labels;
        div()
            .named("image-compare")
            .position(Position::Relative)
            .width(pct(100.0))
            .aspect_ratio(move || read(&ratio).value())
            .overflow(Overflow::Hidden)
            .radius(move || c.get().radius.lg)
            .background(move || Some(c.get().inset))
            .on_measured(move |gui::Placed { bounds, .. }| dims.set((bounds.width, bounds.height)))
            .on_click(move |e| {
                if !read(&click.disabled) {
                    glide_until.set(gui::clock::shifted(gui::clock::current_nanos(), 0.18));
                    focus.focus();
                    tap(at(e.bounds, e.x, e.y, read(&click.orientation)));
                }
            })
            .on_drag(move |e| {
                if read(&gesture.disabled) {
                    start.set(None);
                    dragging.set(false);
                    return;
                }
                match e.phase {
                    DragPhase::Start => {
                        start.set(Some((e.x, e.y, read(&gesture.orientation))));
                        dragging.set(false);
                    }
                    DragPhase::Move => {
                        let Some((x, y, axis)) = start.get_untracked() else {
                            return;
                        };
                        if read(&gesture.orientation) != axis {
                            start.set(None);
                            dragging.set(false);
                            return;
                        }
                        let travel = if axis == ImageCompareOrientation::Vertical {
                            (e.y - y).abs()
                        } else {
                            (e.x - x).abs()
                        };
                        let across = if axis == ImageCompareOrientation::Vertical {
                            (e.x - x).abs()
                        } else {
                            (e.y - y).abs()
                        };
                        if e.kind == gui::layer::PointerKind::Touch
                            && !dragging.get_untracked()
                            && across > 6.0
                            && across > travel
                        {
                            start.set(None);
                            return;
                        }
                        if dragging.get_untracked() || travel > 6.0 {
                            glide_until.set(0);
                            gui::interact::claim_press();
                            dragging.set(true);
                            focus.focus();
                            position.set(at(e.bounds, e.x, e.y, axis));
                        }
                    }
                    DragPhase::End => {
                        if let Some((_, _, axis)) = start.get_untracked().filter(|_| dragging.get_untracked()) {
                            drag(at(e.bounds, e.x, e.y, axis));
                        }
                        start.set(None);
                        dragging.set(false);
                    }
                    DragPhase::Cancel => {
                        start.set(None);
                        dragging.set(false);
                    }
                }
            })
            .child(picture(move || read(&after_src).src, move || read(&b).alt))
            .child(
                div()
                    .position(Position::Absolute)
                    .top(0.0)
                    .left(0.0)
                    .overflow(Overflow::Hidden)
                    .width(move || pct(if vertical() { 100.0 } else { current() }))
                    .height(move || pct(if alternate() { current() } else { 100.0 }))
                    .transition(Properties::WIDTH | Properties::HEIGHT)
                    .duration_ms(glide)
                    .ease(crate::motion::EASE_OUT)
                    .child(
                        div()
                            .position(Position::Absolute)
                            .top(0.0)
                            .left(0.0)
                            .width(move || dims.get().0)
                            .height(move || dims.get().1)
                            .child(picture(move || read(&before_src).src, move || read(&a).alt)),
                    ),
            )
            .child(show(
                move || read(&labels),
                move || {
                    let (a, b) = (l.before_label.clone(), r.after_label.clone());
                    let pill = move || {
                        div()
                            .padding_x(8.0)
                            .padding_y(3.0)
                            .radius(move || c.get().radius.sm)
                            .background(move || Some(c.get().card))
                            .aria_hidden(true)
                            .pass_through()
                    };
                    div()
                        .position(Position::Absolute)
                        .top(8.0)
                        .left(8.0)
                        .right(8.0)
                        .pass_through()
                        .display(Display::Flex)
                        .justify_content(Justify::Between)
                        .child(
                            pill()
                                .opacity(move || if current() > 18.0 { 1.0 } else { 0.0 })
                                .transition(Properties::OPACITY)
                                .duration_ms(150.0)
                                .child(text_bound(move || read(&a))),
                        )
                        .child(
                            pill()
                                .opacity(move || if current() < 82.0 { 1.0 } else { 0.0 })
                                .transition(Properties::OPACITY)
                                .duration_ms(150.0)
                                .child(text_bound(move || read(&b))),
                        )
                },
            ))
            .child(show(
                move || !read(&show_grip),
                move || {
                    let (g, k, name, disabled, done) = (
                        grip.clone(),
                        keys.clone(),
                        caption.clone(),
                        disabled.clone(),
                        keyboard_commit.clone(),
                    );
                    let v = g.orientation;
                    let is_vertical = move || read(&v) == ImageCompareOrientation::Vertical;
                    let x = is_vertical.clone();
                    let y = is_vertical.clone();
                    let line_width = is_vertical.clone();
                    let names = name.clone();
                    div()
                        .position(Position::Absolute)
                        .left(0.0)
                        .top(0.0)
                        .translate_x(move || Calc::px(if x() { 0.0 } else { dims.get().0 * current() / 100.0 }))
                        .translate_y(move || Calc::px(if y() { dims.get().1 * current() / 100.0 } else { 0.0 }))
                        .transition(Properties::TRANSFORM)
                        .duration_ms(glide)
                        .ease(crate::motion::EASE_OUT)
                        .width(move || if line_width() { pct(100.0) } else { px(1.0) })
                        .height(move || if is_vertical() { px(1.0) } else { pct(100.0) })
                        .background(move || Some(c.get().fg))
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .justify_content(Justify::Center)
                        .child(
                            div()
                                .named("image-compare-grip")
                                .role(Role::Slider)
                                .focusable()
                                .track_focus(focus)
                                .interaction(interaction)
                                .hit_slop(10.0)
                                .width(20.0)
                                .height(28.0)
                                .flex_shrink(0.0)
                                .radius(move || c.get().radius.md)
                                .background(move || Some(c.get().card))
                                .ring(move || interaction.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                                .aria_label(move || {
                                    Some(format!(
                                        "Compare {} and {}",
                                        read(&names.before_label),
                                        read(&names.after_label)
                                    ))
                                })
                                .aria_value_range(move || {
                                    let n = current();
                                    ValueRange::default()
                                        .min(0.0)
                                        .max(100.0)
                                        .now(Some(f64::from(n)))
                                        .text(Some(format!(
                                            "{} {:.0}%, {} {:.0}%",
                                            read(&name.before_label),
                                            n,
                                            read(&name.after_label),
                                            100.0 - n
                                        )))
                                })
                                .on_key_down(move |ev| {
                                    if read(&k.disabled) {
                                        return false;
                                    }
                                    let step = if ev.modifiers.shift { 10.0 } else { 1.0 };
                                    let at = position.get_untracked().unwrap_or(50.0);
                                    let next = if ev.is(NamedKey::ArrowLeft) || ev.is(NamedKey::ArrowUp) {
                                        at - step
                                    } else if ev.is(NamedKey::ArrowRight) || ev.is(NamedKey::ArrowDown) {
                                        at + step
                                    } else if ev.is(NamedKey::PageUp) {
                                        at + 10.0
                                    } else if ev.is(NamedKey::PageDown) {
                                        at - 10.0
                                    } else if ev.is(NamedKey::Home) {
                                        0.0
                                    } else if ev.is(NamedKey::End) {
                                        100.0
                                    } else {
                                        return false;
                                    };
                                    let next = percent(next);
                                    glide_until.set(0);
                                    keyed.set(Some(next));
                                    position.set(next);
                                    true
                                })
                                .on_key_up(move |ev| {
                                    let handled = ev.is(NamedKey::ArrowLeft)
                                        || ev.is(NamedKey::ArrowRight)
                                        || ev.is(NamedKey::ArrowUp)
                                        || ev.is(NamedKey::ArrowDown)
                                        || ev.is(NamedKey::Home)
                                        || ev.is(NamedKey::End)
                                        || ev.is(NamedKey::PageUp)
                                        || ev.is(NamedKey::PageDown);
                                    if handled {
                                        if let Some(n) = keyed.get_untracked().filter(|_| !read(&disabled)) {
                                            if let Some(f) = &done {
                                                f.call(n);
                                            }
                                        }
                                        keyed.set(None);
                                    }
                                    handled
                                }),
                        )
                },
            ))
    })
    .into_element()
}
