//! Progressively reveal a host-decoded image, with stable frame geometry.
use crate::evals::scores_parts::OnePress;
use crate::observability::parts::{Mark, Sketch, sketch};
use crate::{read, use_chatcn};
use gui::component::once::component;
use gui::component::{dynamic_view, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Element, div, text, text_bound};
use gui::{Div, ImageSource, Role, ValueRange, image};
use shadcn::{ButtonSize, ButtonVariant, button};

/// A frame ratio supplied as dimensions or a numeric width divided by height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MediaRatio {
    /// Width and height in the same units.
    Size(u32, u32),
    /// Width divided by height.
    Number(f32),
}

impl MediaRatio {
    /// Parse dimensions separated by a colon or a multiplication sign.
    pub fn parse(input: &str) -> Option<Self> {
        let (w, h) = input.split_once([':', 'x', '×'])?;
        let (w, h): (u32, u32) = (w.trim().parse().ok()?, h.trim().parse().ok()?);
        (w > 0 && h > 0).then_some(Self::Size(w, h))
    }

    /// Provide value handling for media ratio.
    pub(crate) fn value(self) -> f32 {
        let ratio = match self {
            Self::Size(w, h) => {
                let number = |n: u32| {
                    let [a, b, c, d] = n.to_be_bytes();
                    f32::from(u16::from_be_bytes([a, b])) * 65_536.0 + f32::from(u16::from_be_bytes([c, d]))
                };
                if w == 0 || h == 0 { 1.0 } else { number(w) / number(h) }
            }
            Self::Number(r) => r,
        };
        if ratio.is_finite() && ratio > 0.0 { ratio } else { 1.0 }
    }

    /// Provide label handling for media ratio.
    pub(crate) fn label(self) -> String {
        match self {
            Self::Size(w, h) if w > 0 && h > 0 => format!("{w}:{h}"),
            _ => format!("{:.2}:1", self.value()),
        }
    }
}
impl Default for MediaRatio {
    fn default() -> Self {
        Self::Size(1, 1)
    }
}

// ImageSource equality is pointer identity. This lets the image node change
// only when host pixels change, leaving the frame and its controls mounted.
/// Decoded for this component.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Decoded(Option<ImageSource>);
impl Eq for Decoded {}

/// Provide picture handling for decoded.
pub(crate) fn picture(
    source: impl Fn() -> Option<ImageSource> + 'static,
    alt: impl Fn() -> String + Clone + 'static,
) -> impl IntoElement {
    dynamic_view(
        move || Decoded(source()),
        move |key| {
            let alt = alt.clone();
            match &key.0 {
                Some(src) => image(src.clone())
                    .position(Position::Absolute)
                    .inset(0.0)
                    .role(Role::Image)
                    .aria_label(move || Some(alt()))
                    .pass_through()
                    .into_element(),
                None => Element::Empty,
            }
        },
    )
}

/// Provide column handling for decoded.
pub(crate) fn column(gap: f32) -> Div {
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(gap)
}
/// Provide row handling for decoded.
pub(crate) fn row(gap: f32) -> Div {
    div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .flex_wrap(true)
        .gap(gap)
}
/// Provide unit handling for decoded.
pub(crate) fn unit(n: f32) -> f32 {
    if n.is_finite() { n.clamp(0.0, 1.0) } else { 0.0 }
}
/// Provide seconds label handling for decoded.
pub(crate) fn seconds_label(seconds: u64) -> String {
    if seconds < 60 {
        format!("{seconds} s")
    } else {
        format!("{} min {} s", seconds / 60, seconds % 60)
    }
}
/// Provide queued handling for decoded.
pub(crate) fn queued(position: Option<u32>) -> String {
    match position {
        Some(1) => "Up next".into(),
        Some(n) if n > 1 => format!("Queued · position {n}"),
        _ => "Queued".into(),
    }
}
/// Provide action handling for decoded.
pub(crate) fn action(name: &'static str, label: &'static str, guard: OnePress, f: Callback<()>) -> Div {
    button(ButtonVariant::Outline, ButtonSize::Sm)
        .named(name)
        .child(text(label))
        .into_div()
        .hit_slop(6.0)
        .on_click(move |_| {
            guard.run(|| {
                f.call(());
            })
        })
}
/// Provide progress label handling for decoded.
pub(crate) fn progress_label(progress: Option<f32>, eta: Option<u64>, base: &str) -> String {
    let percentage = progress.map_or_else(|| base.to_owned(), |v| format!("{base} · {:.0}%", unit(v) * 100.0));
    eta.map_or_else(
        || percentage.clone(),
        |n| format!("{percentage} · about {} left", seconds_label(n)),
    )
}

/// Component state or visual treatment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ImageLoaderStatus {
    /// Queued.
    #[default]
    Queued,
    /// Generating.
    Generating,
    /// Done.
    Done,
    /// Error.
    Error,
}
/// Component state or visual treatment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ImageLoaderVariant {
    /// Denoise.
    #[default]
    Denoise,
    /// Mosaic.
    Mosaic,
    /// Scan.
    Scan,
}
/// Inputs and actions for this component.
#[non_exhaustive]
#[derive(Clone)]
pub struct ImageLoaderProps {
    /// Status.
    pub status: Value<ImageLoaderStatus>,
    /// Alt.
    pub alt: Value<String>,
    /// Src.
    pub src: Value<Option<ImageSource>>,
    /// Variant.
    pub variant: Value<ImageLoaderVariant>,
    /// Progress.
    pub progress: Value<Option<f32>>,
    /// Aspect ratio.
    pub aspect_ratio: Value<MediaRatio>,
    /// Queue position.
    pub queue_position: Value<Option<u32>>,
    /// Eta.
    pub eta: Value<Option<u64>>,
    /// Error.
    pub error: Value<String>,
    /// On retry.
    pub on_retry: Option<Callback<()>>,
    /// On cancel.
    pub on_cancel: Option<Callback<()>>,
    /// Seed.
    pub seed: Value<u64>,
    /// Width.
    pub width: Value<Option<u32>>,
    /// Height.
    pub height: Value<Option<u32>>,
}
impl Default for ImageLoaderProps {
    fn default() -> Self {
        Self {
            status: Value::Fixed(ImageLoaderStatus::Queued),
            alt: Value::Fixed("".to_owned()),
            src: Value::Fixed(None),
            variant: Value::Fixed(ImageLoaderVariant::Denoise),
            progress: Value::Fixed(None),
            aspect_ratio: Value::Fixed(MediaRatio::default()),
            queue_position: Value::Fixed(None),
            eta: Value::Fixed(None),
            error: Value::Fixed("The image could not be created. Try again.".to_owned()),
            on_retry: None,
            on_cancel: None,
            seed: Value::Fixed(0),
            width: Value::Fixed(None),
            height: Value::Fixed(None),
        }
    }
}
impl ImageLoaderProps {
    /// Bind status to a value or getter.
    #[must_use]
    pub fn status<M>(mut self, value: impl IntoValue<ImageLoaderStatus, M>) -> Self {
        self.status = value.into_value();
        self
    }

    /// Bind alt to a value or getter.
    #[must_use]
    pub fn alt<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.alt = value.into_value();
        self
    }

    /// Bind src to a value or getter.
    #[must_use]
    pub fn src<M>(mut self, value: impl IntoValue<Option<ImageSource>, M>) -> Self {
        self.src = value.into_value();
        self
    }

    /// Bind variant to a value or getter.
    #[must_use]
    pub fn variant<M>(mut self, value: impl IntoValue<ImageLoaderVariant, M>) -> Self {
        self.variant = value.into_value();
        self
    }

    /// Bind progress to a value or getter.
    #[must_use]
    pub fn progress<M>(mut self, value: impl IntoValue<Option<f32>, M>) -> Self {
        self.progress = value.into_value();
        self
    }

    /// Bind aspect ratio to a value or getter.
    #[must_use]
    pub fn aspect_ratio<M>(mut self, value: impl IntoValue<MediaRatio, M>) -> Self {
        self.aspect_ratio = value.into_value();
        self
    }

    /// Bind queue position to a value or getter.
    #[must_use]
    pub fn queue_position<M>(mut self, value: impl IntoValue<Option<u32>, M>) -> Self {
        self.queue_position = value.into_value();
        self
    }

    /// Bind eta to a value or getter.
    #[must_use]
    pub fn eta<M>(mut self, value: impl IntoValue<Option<u64>, M>) -> Self {
        self.eta = value.into_value();
        self
    }

    /// Bind error to a value or getter.
    #[must_use]
    pub fn error<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.error = value.into_value();
        self
    }

    /// Register the retry handler.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::from(move |()| f()));
        self
    }

    /// Register the cancel handler.
    #[must_use]
    pub fn on_cancel(mut self, f: impl Fn() + 'static) -> Self {
        self.on_cancel = Some(Callback::from(move |()| f()));
        self
    }

    /// Bind seed to a value or getter.
    #[must_use]
    pub fn seed<M>(mut self, value: impl IntoValue<u64, M>) -> Self {
        self.seed = value.into_value();
        self
    }

    /// Bind width to a value or getter.
    #[must_use]
    pub fn width<M>(mut self, value: impl IntoValue<Option<u32>, M>) -> Self {
        self.width = value.into_value();
        self
    }

    /// Bind height to a value or getter.
    #[must_use]
    pub fn height<M>(mut self, value: impl IntoValue<Option<u32>, M>) -> Self {
        self.height = value.into_value();
        self
    }
}

fn pattern(p: &ImageLoaderProps, c: crate::ChatcnHandle) -> Sketch {
    let t = c.get();
    let progress = read(&p.progress).map_or(0.0, unit);
    let seed = f32::from(u16::try_from(read(&p.seed) % 997).unwrap_or_default());
    let variant = read(&p.variant);
    let cells = match variant {
        ImageLoaderVariant::Denoise => 10_u16,
        ImageLoaderVariant::Mosaic => 7,
        ImageLoaderVariant::Scan => 16,
    };
    let size = 1.0 / f32::from(cells);
    let mut marks = Vec::new();
    for y in 0..cells {
        for x in 0..cells {
            let (x, y) = (f32::from(x), f32::from(y));
            let wave = (x * 5.7 + y * 8.9 + seed).sin();
            let value = match variant {
                ImageLoaderVariant::Denoise => wave.abs() * 0.35,
                ImageLoaderVariant::Mosaic => {
                    if (x + y).rem_euclid(2.0) == 0.0 {
                        0.38
                    } else {
                        wave.abs() * 0.18
                    }
                }
                ImageLoaderVariant::Scan => {
                    if y * size <= progress {
                        0.34
                    } else {
                        0.07
                    }
                }
            };
            let (left, top) = (x * size, y * size);
            marks.push(Mark::Fill {
                pts: vec![
                    (left, top),
                    (left + size, top),
                    (left + size, top + size),
                    (left, top + size),
                ],
                color: t.fg_subtle.opacity(value),
            });
        }
    }
    Sketch { marks, relative: true }
}

/// Show a deterministic preview with bounded drawing work and one accessible progress readout.
pub fn image_loader(p: ImageLoaderProps) -> Element {
    component(move || {
        let c = use_chatcn();
        let (shape, back, fore, alt, action_props, range, visibility, words) = (
            p.clone(),
            p.clone(),
            p.clone(),
            p.alt.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
        );
        let phase = p.status.clone();
        let guard = OnePress::new(|| ());
        let settled = gui::Signal::new(String::new());
        let extent = gui::Signal::new((0.0_f32, 0.0_f32));
        let _watch = gui::watch(
            move || read(&phase),
            move |next, _| {
                settled.set(match next {
                    ImageLoaderStatus::Done => "Image ready".into(),
                    ImageLoaderStatus::Error => "Image generation failed".into(),
                    ImageLoaderStatus::Queued | ImageLoaderStatus::Generating => String::new(),
                })
            },
        );
        let state = move || read(&visibility.status);
        let active = move || matches!(state(), ImageLoaderStatus::Queued | ImageLoaderStatus::Generating);
        let frame_state = p.status.clone();
        let reveal = p.clone();
        let missing = p.clone();
        let edge = p.clone();
        let edge_visible = p.clone();
        let reveal_percent = move || match read(&reveal.status) {
            ImageLoaderStatus::Done => 100.0,
            ImageLoaderStatus::Generating => read(&reveal.progress).map_or(100.0, |n| unit(n) * 100.0),
            ImageLoaderStatus::Queued | ImageLoaderStatus::Error => 0.0,
        };
        let active_visible = active.clone();
        let progress_time = p.clone();
        column(8.0)
            .named("image-loader")
            .child(
                div()
                    .named("image-loader-frame")
                    .position(Position::Relative)
                    .width(pct(100.0))
                    .overflow(Overflow::Hidden)
                    .on_measured(move |gui::Placed { bounds, .. }| extent.set((bounds.width, bounds.height)))
                    .aspect_ratio(move || match (read(&shape.width), read(&shape.height)) {
                        (Some(w), Some(h)) if w > 0 && h > 0 => MediaRatio::Size(w, h).value(),
                        _ => read(&shape.aspect_ratio).value(),
                    })
                    .background(move || Some(c.get().inset))
                    .radius(move || c.get().radius.lg)
                    .border(1.0)
                    .border_color(move || c.get().border)
                    .child(show(
                        move || read(&frame_state) != ImageLoaderStatus::Done,
                        move || {
                            let p = back.clone();
                            sketch(move || pattern(&p, c))
                        },
                    ))
                    .child(
                        div()
                            .position(Position::Absolute)
                            .top(0.0)
                            .left(0.0)
                            .right(0.0)
                            .height(move || pct(reveal_percent()))
                            .transition(Properties::HEIGHT)
                            .duration_ms(move || if gui::environment::reduced_motion() { 0.0 } else { 300.0 })
                            .ease(crate::motion::EASE_OUT)
                            .overflow(Overflow::Hidden)
                            .child(
                                div()
                                    .position(Position::Absolute)
                                    .top(0.0)
                                    .left(0.0)
                                    .width(move || extent.get().0)
                                    .height(move || extent.get().1)
                                    .child(picture(move || read(&fore.src), move || read(&alt))),
                            ),
                    )
                    .child(show(
                        move || {
                            read(&edge_visible.status) == ImageLoaderStatus::Generating
                                && read(&edge_visible.variant) == ImageLoaderVariant::Scan
                                && read(&edge_visible.progress).is_some()
                        },
                        move || {
                            let progress = edge.progress.clone();
                            div()
                                .position(Position::Absolute)
                                .left(0.0)
                                .right(0.0)
                                .top(move || pct(unit(read(&progress).unwrap_or_default()) * 100.0))
                                .height(1.0)
                                .background(move || Some(c.get().fg_muted))
                                .pass_through()
                                .aria_hidden(true)
                        },
                    ))
                    .child(show(
                        move || read(&missing.status) == ImageLoaderStatus::Done && read(&missing.src).is_none(),
                        move || {
                            text("Image preview unavailable")
                                .position(Position::Absolute)
                                .left(8.0)
                                .bottom(8.0)
                                .text_size(12.0)
                                .text_color(move || c.get().fg_muted)
                        },
                    ))
                    .child(show(
                        move || active_visible(),
                        move || {
                            let status = words.clone();
                            let t = progress_time.clone();
                            text_bound(move || match read(&status.status) {
                                ImageLoaderStatus::Queued => {
                                    progress_label(None, read(&status.eta), &queued(read(&status.queue_position)))
                                }
                                _ => progress_label(read(&status.progress), read(&status.eta), "Creating image"),
                            })
                            .named("image-loader-status")
                            .role(Role::ProgressIndicator)
                            .aria_value_range(move || {
                                ValueRange::default()
                                    .min(0.0)
                                    .max(100.0)
                                    .now(read(&t.progress).map(|n| f64::from(unit(n) * 100.0)))
                                    .text(Some(progress_label(read(&t.progress), read(&t.eta), "Creating image")))
                            })
                            .position(Position::Absolute)
                            .bottom(8.0)
                            .left(8.0)
                            .padding(6.0)
                            .text_size(12.0)
                            .radius(move || c.get().radius.md)
                            .background(move || Some(c.get().card))
                        },
                    )),
            )
            .child(dynamic_view(
                move || read(&range.status),
                move |state| match state {
                    ImageLoaderStatus::Error => {
                        let error = action_props.error.clone();
                        row(8.0)
                            .child(text_bound(move || read(&error)).text_color(move || c.get().status.red.fg))
                            .when_some(action_props.on_retry.clone(), |d, f| {
                                d.child(action("image-loader-retry", "Retry", guard, f))
                            })
                    }
                    ImageLoaderStatus::Queued | ImageLoaderStatus::Generating => row(8.0)
                        .when_some(action_props.on_cancel.clone(), |d, f| {
                            d.child(action("image-loader-cancel", "Cancel", guard, f))
                        }),
                    ImageLoaderStatus::Done => div(),
                },
            ))
            .child(crate::conversation::parts::announcer(
                "image-loader-announcement",
                move || settled.get(),
            ))
    })
    .into_element()
}
