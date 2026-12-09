//! A screenshot that resolves from rows of text.
use super::section::{Slot, Visibility, after, frame, section};
use gui::component::{dynamic_view, once::component, show};
use gui::prelude::*;
use gui::{Callback, Element, ImageSource, Scope, Signal, div, image, text, text_bound};

/// Screenshot and reveal options. The caller supplies decoded images and ASCII rows.
#[derive(Clone)]
#[non_exhaustive]
pub struct HeroAsciiProps {
    /// Heading shown above the demo.
    pub title: String,
    /// Supporting description.
    pub description: String,
    /// Optional section actions.
    pub actions: Option<Slot>,
    /// Source image.
    pub src: Option<ImageSource>,
    /// Accessible description of the image.
    pub alt: String,
    /// Image for a dark theme.
    pub dark_src: Option<ImageSource>,
    /// Rows of ASCII art shown before the image appears.
    pub rows: Vec<String>,
    /// Width divided by height.
    pub aspect_ratio: f32,
    /// Whether to show the browser frame.
    pub frame: bool,
    /// Address shown in the browser frame.
    pub url: String,
    /// Duration in milliseconds.
    pub duration: u64,
    /// Minimum visible fraction required to start the reveal.
    pub threshold: f32,
    /// Column count override for the ASCII art.
    pub columns: Option<usize>,
    /// Whether to show the image immediately.
    pub image_start: bool,
    /// Host-reported fraction visible, from zero to one.
    pub visible_fraction: gui::value::Value<f32>,
    /// Called when the image reveal completes.
    pub on_revealed: Option<Callback<()>>,
}

impl Default for HeroAsciiProps {
    fn default() -> Self {
        Self {
            title: String::new(),
            description: String::new(),
            actions: None,
            src: None,
            alt: String::new(),
            dark_src: None,
            rows: Vec::new(),
            aspect_ratio: 1.6,
            frame: true,
            url: String::new(),
            duration: 2600,
            threshold: 0.5,
            columns: None,
            image_start: false,
            visible_fraction: gui::value::Value::Fixed(1.0),
            on_revealed: None,
        }
    }
}

impl HeroAsciiProps {
    setters!(title: String, description: String, actions: Option<Slot>, src: Option<ImageSource>,
        alt: String, dark_src: Option<ImageSource>, rows: Vec<String>, aspect_ratio: f32, frame: bool,
        url: String, duration: u64, threshold: f32, columns: Option<usize>, image_start: bool);
    /// Set the visible fraction binding.
    pub fn visible_fraction<M>(mut self, value: impl gui::value::IntoValue<f32, M>) -> Self {
        self.visible_fraction = value.into_value();
        self
    }
    /// Set the revealed callback.
    pub fn on_revealed(mut self, action: impl Fn() + 'static) -> Self {
        self.on_revealed = Some(Callback::new(move |()| action()));
        self
    }
}

/// Mount the ASCII hero.
#[must_use]
pub fn hero_ascii(props: HeroAsciiProps) -> Element {
    component(move || {
        let p = props;
        let scope = Scope::new();
        let done = Signal::new(false);
        let started = Signal::new(None::<u64>);
        let elapsed = Signal::new(0_u64);
        let viewport = Visibility::new();
        let visible = p.visible_fraction.clone();
        let threshold = if p.threshold.is_finite() {
            p.threshold.clamp(0.0, 1.0)
        } else {
            0.5
        };
        let has_source = p.src.is_some();
        let trigger =
            move || has_source && viewport.share() > 0.0 && viewport.share().min(crate::read(&visible)) >= threshold;
        let callback = p.on_revealed.clone();
        let duration = p.duration;
        let start = move || {
            if started.get_untracked().is_none() {
                started.set(Some(gui::clock::current_nanos()));
                let reduced = gui::environment::reduced_motion();
                reveal(
                    scope,
                    elapsed,
                    started,
                    done,
                    if reduced { 150 } else { duration },
                    callback.clone(),
                );
            }
        };
        let initial = start.clone();
        let initial_trigger = trigger.clone();
        gui::on_mounted(move || {
            if initial_trigger() {
                initial();
            }
        });
        let _visible = gui::watch(trigger, move |visible, _| {
            if *visible {
                start();
            }
        });
        let rows = p.rows;
        let width = Signal::new(0.0_f32);
        let columns = p.columns;
        let theme = crate::use_chatcn();
        let alt = p.alt;
        let plate = if let Some(source) = p.src {
            let dark = p.dark_src;
            let scheme = shadcn::use_theme();
            let picture = dynamic_view(
                move || scheme.scheme(),
                move |scheme| {
                    let chosen = if *scheme == shadcn::theme::Scheme::Dark {
                        dark.clone().unwrap_or_else(|| source.clone())
                    } else {
                        source.clone()
                    };
                    image(chosen)
                        .width(gui::pct(100.0))
                        .aspect_ratio(super::section::aspect(p.aspect_ratio, 1.6))
                        .opacity(move || if done.get() { 1.0 } else { 0.0 })
                        .transition(Properties::OPACITY)
                        .duration_ms(200.0)
                },
            );
            super::section::column(4.0)
                .position(Position::Relative)
                .overflow(Overflow::Hidden)
                .on_measured(move |gui::Placed { bounds, .. }| width.set(bounds.width))
                .child(picture)
                .role(gui::Role::Image)
                .aria_label(Some(alt))
                .child(show(
                    move || !done.get(),
                    move || {
                        let rows = rows.clone();
                        div().position(Position::Absolute).inset(0.0).aria_hidden(true).child(
                            text_bound(move || {
                                let count = rows
                                    .len()
                                    .saturating_mul(usize::try_from(elapsed.get()).unwrap_or(usize::MAX))
                                    .checked_div(usize::try_from(duration.max(1)).unwrap_or(usize::MAX))
                                    .unwrap_or(0);
                                let cols = columns.unwrap_or(if width.get() < 420.0 {
                                    48
                                } else if width.get() < 680.0 {
                                    72
                                } else {
                                    128
                                });
                                rows.iter()
                                    .enumerate()
                                    .map(|(index, line)| {
                                        if index < count {
                                            String::new()
                                        } else {
                                            line.chars().take(cols).collect::<String>()
                                        }
                                    })
                                    .collect::<Vec<_>>()
                                    .join("\n")
                            })
                            .text_color(move || theme.get().fg_muted)
                            .font_family(move || theme.mono())
                            .text_size(9.0),
                        )
                    },
                ))
        } else {
            super::section::column(0.0).child(text("Screenshot unavailable"))
        };
        let stage = if p.frame {
            frame().child(text(p.url)).child(plate)
        } else {
            plate
        };
        section(
            &p.title,
            &p.description,
            p.actions.as_ref(),
            stage
                .named("hero-ascii-plate")
                .on_measured(move |gui::Placed { bounds, .. }| viewport.update(bounds)),
            true,
            true,
            p.image_start,
        )
    })
    .into_element()
}

fn reveal(
    scope: Scope,
    elapsed: Signal<u64>,
    started: Signal<Option<u64>>,
    done: Signal<bool>,
    duration: u64,
    callback: Option<Callback<()>>,
) {
    let Some(start) = started.get_untracked() else { return };
    let ms = gui::clock::current_nanos().saturating_sub(start) / 1_000_000;
    elapsed.set(ms);
    if ms >= duration {
        done.set(true);
        if let Some(callback) = callback {
            callback.call(());
        }
    } else {
        after(scope, duration.saturating_sub(ms).min(32), move || {
            reveal(scope, elapsed, started, done, duration, callback.clone())
        });
    }
}
