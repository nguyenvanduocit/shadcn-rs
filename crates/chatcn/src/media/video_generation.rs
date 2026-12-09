//! Video render progress and transport over host-provided decoded frames.
use super::{
    image_generation::{GenerationStatus, prompt_line},
    image_loader::{
        ImageLoaderProps, ImageLoaderStatus, ImageLoaderVariant, MediaRatio, action, column, image_loader, picture,
        queued, row, unit,
    },
};
use crate::evals::scores_parts::OnePress;
use crate::primitives::dialog::{DialogSize, dialog};
use crate::{read, use_chatcn};
use gui::component::once::component;
use gui::component::{dynamic_view, once::use_model, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, DragPhase, ImageSource, Key, NamedKey, Role, Signal, ValueRange};
use gui::{Callback, Element, div, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};
use std::{cell::Cell, rc::Rc, time::Duration};

/// Video resolution supplied by the provider.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VideoResolution {
    /// Display name, for example 1080p.
    Label(String),
    /// Exact dimensions in pixels.
    Size(u32, u32),
}

/// Inputs and actions for this component.
#[non_exhaustive]
#[derive(Clone)]
pub struct VideoPlayerProps {
    /// Src.
    pub src: Value<Option<String>>,
    /// Poster.
    pub poster: Value<Option<ImageSource>>,
    /// Frame.
    pub frame: Value<Option<ImageSource>>,
    /// Title.
    pub title: Value<String>,
    /// Duration.
    pub duration: Value<f64>,
    /// Aspect ratio.
    pub aspect_ratio: Value<MediaRatio>,
    /// Auto play.
    pub auto_play: Value<bool>,
    /// Loop playback.
    pub loop_playback: Value<bool>,
    /// Default muted.
    pub default_muted: bool,
    /// Playing.
    pub playing: Bind<bool>,
    /// Muted.
    pub muted: Bind<Option<bool>>,
    /// Current time.
    pub current_time: Value<f64>,
    /// On seek.
    pub on_seek: Option<Callback<f64>>,
}
impl Default for VideoPlayerProps {
    fn default() -> Self {
        Self {
            src: Value::Fixed(None),
            poster: Value::Fixed(None),
            frame: Value::Fixed(None),
            title: Value::Fixed("Video player".to_owned()),
            duration: Value::Fixed(0.0),
            aspect_ratio: Value::Fixed(MediaRatio::Size(16, 9)),
            auto_play: Value::Fixed(false),
            loop_playback: Value::Fixed(false),
            default_muted: false,
            playing: Bind::default(),
            muted: Bind::default(),
            current_time: Value::Fixed(0.0),
            on_seek: None,
        }
    }
}
impl VideoPlayerProps {
    setters!(default_muted: bool, playing: Bind<bool>, muted: Bind<Option<bool>>);
    /// Bind src to a value or getter.
    #[must_use]
    pub fn src<M>(mut self, value: impl IntoValue<Option<String>, M>) -> Self {
        self.src = value.into_value();
        self
    }

    /// Bind poster to a value or getter.
    #[must_use]
    pub fn poster<M>(mut self, value: impl IntoValue<Option<ImageSource>, M>) -> Self {
        self.poster = value.into_value();
        self
    }

    /// Bind frame to a value or getter.
    #[must_use]
    pub fn frame<M>(mut self, value: impl IntoValue<Option<ImageSource>, M>) -> Self {
        self.frame = value.into_value();
        self
    }

    /// Bind title to a value or getter.
    #[must_use]
    pub fn title<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.title = value.into_value();
        self
    }

    /// Bind duration to a value or getter.
    #[must_use]
    pub fn duration<M>(mut self, value: impl IntoValue<f64, M>) -> Self {
        self.duration = value.into_value();
        self
    }

    /// Bind aspect ratio to a value or getter.
    #[must_use]
    pub fn aspect_ratio<M>(mut self, value: impl IntoValue<MediaRatio, M>) -> Self {
        self.aspect_ratio = value.into_value();
        self
    }

    /// Bind auto play to a value or getter.
    #[must_use]
    pub fn auto_play<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.auto_play = value.into_value();
        self
    }

    /// Bind loop playback to a value or getter.
    #[must_use]
    pub fn loop_playback<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.loop_playback = value.into_value();
        self
    }

    /// Bind current time to a value or getter.
    #[must_use]
    pub fn current_time<M>(mut self, value: impl IntoValue<f64, M>) -> Self {
        self.current_time = value.into_value();
        self
    }

    /// Register the seek handler.
    #[must_use]
    pub fn on_seek(mut self, f: impl Fn(f64) + 'static) -> Self {
        self.on_seek = Some(Callback::from(f));
        self
    }
}
impl VideoPlayerProps {
    /// Initial playing when locally owned.
    pub fn default_playing(mut self, value: bool) -> Self {
        self.playing = self.playing.with_default(value);
        self
    }
    /// Observe playing changes.
    pub fn on_playing_change(mut self, action: impl Into<Callback<bool>>) -> Self {
        self.playing = self.playing.on_change(action);
        self
    }

    /// Observe mute toggles. A host model can also bind the mute state directly.
    pub fn on_muted_change(mut self, action: impl Fn(bool) + 'static) -> Self {
        self.muted = self.muted.on_change(move |next: Option<bool>| {
            if let Some(next) = next {
                action(next);
            }
        });
        self
    }
}

/// Inputs and actions for this component.
#[non_exhaustive]
#[derive(Clone)]
pub struct VideoGenerationProps {
    /// Prompt.
    pub prompt: Value<String>,
    /// Status.
    pub status: Value<GenerationStatus>,
    /// Progress.
    pub progress: Value<Option<f32>>,
    /// Queue position.
    pub queue_position: Value<Option<u32>>,
    /// Eta ms.
    pub eta_ms: Value<Option<u64>>,
    /// Poster src.
    pub poster_src: Value<Option<ImageSource>>,
    /// Src.
    pub src: Value<Option<String>>,
    /// Duration.
    pub duration: Value<f64>,
    /// Resolution.
    pub resolution: Value<Option<VideoResolution>>,
    /// Fps.
    pub fps: Value<Option<u32>>,
    /// Audio.
    pub audio: Value<Option<bool>>,
    /// Aspect ratio.
    pub aspect_ratio: Value<MediaRatio>,
    /// Settings.
    pub settings: Value<Vec<String>>,
    /// Actions.
    pub actions: Vec<Element>,
    /// On retry.
    pub on_retry: Option<Callback<()>>,
    /// On cancel.
    pub on_cancel: Option<Callback<()>>,
    /// On edit prompt.
    pub on_edit_prompt: Option<Callback<()>>,
    /// On download.
    pub on_download: Option<Callback<()>>,
    /// Auto play.
    pub auto_play: Value<bool>,
    /// Loop playback.
    pub loop_playback: Value<bool>,
    /// Error text.
    pub error_text: Value<String>,
    /// Blocked text.
    pub blocked_text: Value<String>,
    /// Player.
    pub player: VideoPlayerProps,
}
impl Default for VideoGenerationProps {
    fn default() -> Self {
        Self {
            prompt: Value::Fixed("".to_owned()),
            status: Value::Fixed(GenerationStatus::Queued),
            progress: Value::Fixed(None),
            queue_position: Value::Fixed(None),
            eta_ms: Value::Fixed(None),
            poster_src: Value::Fixed(None),
            src: Value::Fixed(None),
            duration: Value::Fixed(0.0),
            resolution: Value::Fixed(None),
            fps: Value::Fixed(None),
            audio: Value::Fixed(None),
            aspect_ratio: Value::Fixed(MediaRatio::Size(16, 9)),
            settings: Value::Fixed(Vec::new()),
            actions: Vec::new(),
            on_retry: None,
            on_cancel: None,
            on_edit_prompt: None,
            on_download: None,
            auto_play: Value::Fixed(false),
            loop_playback: Value::Fixed(false),
            error_text: Value::Fixed("Video generation failed. Try again.".to_owned()),
            blocked_text: Value::Fixed("The provider declined this prompt. Edit the prompt to try again.".to_owned()),
            player: VideoPlayerProps::default(),
        }
    }
}
impl VideoGenerationProps {
    setters!(actions: Vec<Element>, player: VideoPlayerProps);
    /// Bind prompt to a value or getter.
    #[must_use]
    pub fn prompt<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.prompt = value.into_value();
        self
    }

    /// Bind status to a value or getter.
    #[must_use]
    pub fn status<M>(mut self, value: impl IntoValue<GenerationStatus, M>) -> Self {
        self.status = value.into_value();
        self
    }

    /// Bind progress to a value or getter.
    #[must_use]
    pub fn progress<M>(mut self, value: impl IntoValue<Option<f32>, M>) -> Self {
        self.progress = value.into_value();
        self
    }

    /// Bind queue position to a value or getter.
    #[must_use]
    pub fn queue_position<M>(mut self, value: impl IntoValue<Option<u32>, M>) -> Self {
        self.queue_position = value.into_value();
        self
    }

    /// Bind eta ms to a value or getter.
    #[must_use]
    pub fn eta_ms<M>(mut self, value: impl IntoValue<Option<u64>, M>) -> Self {
        self.eta_ms = value.into_value();
        self
    }

    /// Bind poster src to a value or getter.
    #[must_use]
    pub fn poster_src<M>(mut self, value: impl IntoValue<Option<ImageSource>, M>) -> Self {
        self.poster_src = value.into_value();
        self
    }

    /// Bind src to a value or getter.
    #[must_use]
    pub fn src<M>(mut self, value: impl IntoValue<Option<String>, M>) -> Self {
        self.src = value.into_value();
        self
    }

    /// Bind duration to a value or getter.
    #[must_use]
    pub fn duration<M>(mut self, value: impl IntoValue<f64, M>) -> Self {
        self.duration = value.into_value();
        self
    }

    /// Bind resolution to a value or getter.
    #[must_use]
    pub fn resolution<M>(mut self, value: impl IntoValue<Option<VideoResolution>, M>) -> Self {
        self.resolution = value.into_value();
        self
    }

    /// Bind fps to a value or getter.
    #[must_use]
    pub fn fps<M>(mut self, value: impl IntoValue<Option<u32>, M>) -> Self {
        self.fps = value.into_value();
        self
    }

    /// Bind audio to a value or getter.
    #[must_use]
    pub fn audio<M>(mut self, value: impl IntoValue<Option<bool>, M>) -> Self {
        self.audio = value.into_value();
        self
    }

    /// Bind aspect ratio to a value or getter.
    #[must_use]
    pub fn aspect_ratio<M>(mut self, value: impl IntoValue<MediaRatio, M>) -> Self {
        self.aspect_ratio = value.into_value();
        self
    }

    /// Bind settings to a value or getter.
    #[must_use]
    pub fn settings<M>(mut self, value: impl IntoValue<Vec<String>, M>) -> Self {
        self.settings = value.into_value();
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

    /// Register the edit prompt handler.
    #[must_use]
    pub fn on_edit_prompt(mut self, f: impl Fn() + 'static) -> Self {
        self.on_edit_prompt = Some(Callback::from(move |()| f()));
        self
    }

    /// Register the download handler.
    #[must_use]
    pub fn on_download(mut self, f: impl Fn() + 'static) -> Self {
        self.on_download = Some(Callback::from(move |()| f()));
        self
    }

    /// Bind auto play to a value or getter.
    #[must_use]
    pub fn auto_play<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.auto_play = value.into_value();
        self
    }

    /// Bind loop playback to a value or getter.
    #[must_use]
    pub fn loop_playback<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.loop_playback = value.into_value();
        self
    }

    /// Bind error text to a value or getter.
    #[must_use]
    pub fn error_text<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.error_text = value.into_value();
        self
    }

    /// Bind blocked text to a value or getter.
    #[must_use]
    pub fn blocked_text<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.blocked_text = value.into_value();
        self
    }
}

fn finite(value: f64) -> f64 {
    if value.is_finite() { value.max(0.0) } else { 0.0 }
}
fn limits(p: &VideoPlayerProps) -> (f64, f64) {
    let total = finite(read(&p.duration));
    (finite(read(&p.current_time)).min(total), total)
}
fn time(n: f64) -> String {
    format!("{:.0}:{:02.0}", (n / 60.0).floor(), n.floor() % 60.0)
}
fn letter(e: &gui::KeyEvent, key: &str) -> bool {
    matches!(&e.key,Key::Character(s) if s.eq_ignore_ascii_case(key))
}
fn ratio(time: f64, length: f64) -> f32 {
    if length <= 0.0 {
        return 0.0;
    }
    Duration::from_secs_f64((time / length).clamp(0.0, 1.0)).as_secs_f32()
}

/// Display one video playback surface. The host owns decoding and media time.
pub fn video_player(p: VideoPlayerProps) -> Element {
    component(move || {
        let c = use_chatcn();
        let playing = use_model(p.playing.clone());
        let muted = use_model(p.muted.clone());
        let mute = move || muted.get().flatten().unwrap_or(p.default_muted);
        let visible = Signal::new(true);
        let fullscreen = Signal::new(false);
        let timer = Rc::new(Cell::new(None::<gui::clock::TimerId>));
        let cleanup = timer.clone();
        gui::on_cleanup(move || {
            if let Some(id) = cleanup.take() {
                gui::clock::cancel(id);
            }
        });
        let activity = move || {
            if let Some(id) = timer.take() {
                gui::clock::cancel(id);
            }
            visible.set(true);
            if playing.get_untracked() == Some(true) {
                timer.set(Some(gui::clock::after(Duration::from_secs(2), move || {
                    visible.set(false)
                })));
            }
        };
        let play_timer = activity.clone();
        let _playing = gui::watch(move || playing.get(), move |_, _| play_timer());
        let initial = p.auto_play.clone();
        gui::on_mounted(move || {
            if read(&initial) {
                playing.set(true);
            }
        });
        let auto = p.clone();
        let _autoplay = gui::watch(
            move || (read(&auto.src), read(&auto.auto_play)),
            move |(_, auto), _| {
                if *auto && playing.get_untracked() != Some(true) {
                    playing.set(true);
                }
            },
        );
        let seek_props = p.clone();
        let seek = move |n: f64| {
            if n.is_finite() {
                if let Some(f) = &seek_props.on_seek {
                    f.call(n.clamp(0.0, limits(&seek_props).1));
                }
            }
        };
        let end = p.clone();
        let wrap = p.loop_playback.clone();
        let end_seek = seek.clone();
        let _end = gui::watch(
            move || {
                let (now, total) = limits(&end);
                total > 0.0 && now >= total
            },
            move |done, _| {
                if *done && playing.get_untracked() == Some(true) {
                    if read(&wrap) {
                        end_seek(0.0);
                    } else {
                        playing.set(false);
                    }
                }
            },
        );
        let toggle_props = p.clone();
        let toggle_seek = seek.clone();
        let toggle = move || {
            let on = playing.get_untracked() == Some(true);
            let (now, total) = limits(&toggle_props);
            if !on && total > 0.0 && now >= total {
                toggle_seek(0.0);
            }
            playing.set(!on);
        };
        let direction = primitives::use_direction(None);
        let frame = p.clone();
        let video = move |full: bool| {
            let (p, seek, toggle, activity) = (frame.clone(), seek.clone(), toggle.clone(), activity.clone());
            let (image, alt, aspect, scrub, range, label, keys, caption) = (
                p.clone(),
                p.title.clone(),
                p.aspect_ratio.clone(),
                p.clone(),
                p.clone(),
                p.clone(),
                p.clone(),
                p.clone(),
            );
            let interaction = Interaction::new();
            let visible_now = move || playing.get() != Some(true) || visible.get() || interaction.focus_within();
            let click_seek = seek.clone();
            let key_seek = seek.clone();
            let click_toggle = toggle.clone();
            let drag_seek = seek.clone();
            let drag = Signal::new(None::<f32>);
            let jump = move |x: f32, b: gui::Bounds| {
                let portion = unit((x - b.x) / b.width.max(1.0));
                let portion = if direction.get() == Direction::Rtl {
                    1.0 - portion
                } else {
                    portion
                };
                f64::from(portion) * limits(&scrub).1
            };
            let click_jump = jump.clone();
            column(0.0)
                .named("video-player")
                .role(Role::Group)
                .aria_label(move || Some(read(&caption.title)))
                .focusable()
                .interaction(interaction)
                .position(Position::Relative)
                .overflow(Overflow::Hidden)
                .radius(move || c.get().radius.lg)
                .width(pct(100.0))
                .aspect_ratio(move || read(&aspect).value())
                .background(move || Some(c.get().inset))
                .on_pointer_move(move |_| activity())
                .on_key_down(move |e| {
                    if e.repeat && (e.is(NamedKey::Space) || letter(e, "k") || letter(e, "m") || letter(e, "f")) {
                        return true;
                    }
                    let (now, total) = limits(&keys);
                    let arrow = if direction.get() == Direction::Rtl { -5.0 } else { 5.0 };
                    if e.is(NamedKey::Space) || letter(e, "k") {
                        toggle();
                    } else if letter(e, "m") {
                        muted.set(Some(!mute()));
                    } else if letter(e, "f") {
                        fullscreen.set(!fullscreen.get_untracked());
                    } else if e.is(NamedKey::ArrowLeft) {
                        key_seek(now - arrow);
                    } else if e.is(NamedKey::ArrowRight) {
                        key_seek(now + arrow);
                    } else if e.is(NamedKey::Home) {
                        key_seek(0.0);
                    } else if e.is(NamedKey::End) {
                        key_seek(total);
                    } else {
                        return false;
                    }
                    true
                })
                .child(picture(
                    move || read(&image.frame).or_else(|| read(&image.poster)),
                    move || read(&alt),
                ))
                .child(
                    column(6.0)
                        .named("video-player-controls")
                        .position(Position::Absolute)
                        .bottom(0.0)
                        .left(0.0)
                        .right(0.0)
                        .padding(8.0)
                        .background(move || Some(c.get().card))
                        .opacity(move || if visible_now() { 1.0 } else { 0.0 })
                        .pass_through_all(move || !visible_now())
                        .child(
                            div()
                                .named("video-player-scrubber")
                                .role(Role::Slider)
                                .focusable()
                                .aria_label(Some("Video position".to_owned()))
                                .height(12.0)
                                .hit_slop(6.0)
                                .position(Position::Relative)
                                .radius(999.0)
                                .background(move || Some(c.get().inset))
                                .aria_value_range(move || {
                                    let (now, total) = limits(&range);
                                    ValueRange::default()
                                        .min(0.0)
                                        .max(total)
                                        .now(Some(now))
                                        .text(Some(format!("{:.1} seconds of {:.1} seconds", now, total)))
                                })
                                .on_click(move |e| click_seek(click_jump(e.x, e.bounds)))
                                .on_drag(move |e| match e.phase {
                                    DragPhase::Start => drag.set(Some(e.x)),
                                    DragPhase::Move => {
                                        if drag
                                            .get_untracked()
                                            .is_some_and(|x| (e.x - x).abs() > primitives::carousel::CLICK_SLOP)
                                        {
                                            gui::interact::claim_press();
                                            drag_seek(jump(e.x, e.bounds));
                                        }
                                    }
                                    DragPhase::End | DragPhase::Cancel => drag.set(None),
                                })
                                .child(
                                    div()
                                        .position(Position::Absolute)
                                        .top(0.0)
                                        .bottom(0.0)
                                        .left(0.0)
                                        .pass_through()
                                        .width(move || {
                                            let (now, total) = limits(&label);
                                            pct(ratio(now, total) * 100.0)
                                        })
                                        .background(move || Some(c.get().accent))
                                        .radius(999.0),
                                ),
                        )
                        .child(
                            row(6.0)
                                .child(
                                    button(ButtonVariant::Ghost, ButtonSize::Sm)
                                        .named("video-player-play")
                                        .child(text_bound(move || {
                                            if playing.get() == Some(true) { "Pause" } else { "Play" }.to_owned()
                                        }))
                                        .on_click(move |_| click_toggle()),
                                )
                                .child(
                                    button(ButtonVariant::Ghost, ButtonSize::Sm)
                                        .named("video-player-mute")
                                        .into_div()
                                        .aria_pressed(move || Some(gui::Toggled::from(mute())))
                                        .child(text_bound(move || if mute() { "Unmute" } else { "Mute" }.to_owned()))
                                        .on_click(move |_| muted.set(Some(!mute()))),
                                )
                                .child(text_bound(move || {
                                    let (now, total) = limits(&p);
                                    format!("{} / {}", time(now), time(total))
                                }))
                                .child(
                                    button(ButtonVariant::Ghost, ButtonSize::Sm)
                                        .named("video-player-fullscreen")
                                        .child(text(if full { "Exit full screen" } else { "Full screen" }))
                                        .on_click(move |_| fullscreen.set(!full)),
                                ),
                        ),
                )
        };
        column(0.0)
            .child(video(false))
            .child(dialog(DialogSize::Full, "Video", move |panel| panel.child(video(true))).open(fullscreen))
    })
    .into_element()
}

/// Show a video render and attach playback when the provider supplies its clip.
pub fn video_generation(p: VideoGenerationProps) -> Element {
    component(move || {
        let c = use_chatcn();
        let guard = OnePress::new(|| ());
        let (summary, visible, spoken, render, frame, done, actions, error) = (
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
        );
        let show_copy = p.prompt.clone();
        let words = p.prompt.clone();
        column(10.0)
            .named("video-generation")
            .child(show(
                move || !read(&show_copy).is_empty(),
                move || {
                    let prompt = words.clone();
                    prompt_line("video-generation-prompt", move || read(&prompt))
                },
            ))
            .child(
                text_bound(move || {
                    let mut facts = vec![read(&summary.aspect_ratio).label()];
                    if let Some(n) = read(&summary.resolution) {
                        facts.push(match n {
                            VideoResolution::Label(s) => s,
                            VideoResolution::Size(w, h) => format!("{w} × {h}"),
                        });
                    }
                    if read(&summary.duration) > 0.0 {
                        facts.push(format!("{} s", read(&summary.duration)));
                    }
                    if let Some(n) = read(&summary.fps) {
                        facts.push(format!("{n} fps"));
                    }
                    if let Some(audio) = read(&summary.audio) {
                        facts.push(if audio { "With audio" } else { "No audio" }.into());
                    }
                    facts.extend(read(&summary.settings));
                    facts.join(" · ")
                })
                .text_size(12.0)
                .text_color(move || c.get().fg_muted),
            )
            .child(crate::conversation::parts::announcer(
                "video-generation-announcement",
                move || match read(&spoken.status) {
                    GenerationStatus::Queued => queued(read(&spoken.queue_position)),
                    GenerationStatus::Generating => "Rendering video".into(),
                    GenerationStatus::Done => "Video ready".into(),
                    GenerationStatus::Failed => "Video generation failed".into(),
                    GenerationStatus::Blocked => "Video was not created".into(),
                },
            ))
            .child(show(
                move || {
                    matches!(
                        read(&visible.status),
                        GenerationStatus::Queued | GenerationStatus::Generating
                    )
                },
                move || {
                    let (p, poster) = (render.clone(), frame.poster_src.clone());
                    let (state, progress, eta, queue) = (
                        p.status.clone(),
                        p.progress.clone(),
                        p.eta_ms.clone(),
                        p.queue_position.clone(),
                    );
                    let ratio = p.aspect_ratio.clone();
                    column(6.0)
                        .child(image_loader(
                            ImageLoaderProps::default()
                                .variant(ImageLoaderVariant::Scan)
                                .status(move || {
                                    if read(&state) == GenerationStatus::Queued {
                                        ImageLoaderStatus::Queued
                                    } else {
                                        ImageLoaderStatus::Generating
                                    }
                                })
                                .src(move || read(&poster))
                                .aspect_ratio(move || read(&ratio))
                                .alt("Video poster".to_owned())
                                .progress(move || read(&progress).map(|n| n / 100.0))
                                .queue_position(move || read(&queue))
                                .eta(move || read(&eta).map(|n| n.div_ceil(1000))),
                        ))
                        .when_some(p.on_cancel, |d, f| {
                            d.child(action("video-generation-cancel", "Cancel", guard, f))
                        })
                },
            ))
            .child(show(
                move || read(&done.status) == GenerationStatus::Done && read(&done.src).is_some(),
                move || {
                    let p = actions.clone();
                    column(6.0)
                        .child(video_player(VideoPlayerProps {
                            src: p.src,
                            poster: p.poster_src,
                            duration: p.duration,
                            aspect_ratio: p.aspect_ratio,
                            auto_play: p.auto_play,
                            loop_playback: p.loop_playback,
                            ..p.player
                        }))
                        .child(row(6.0).children(p.actions).when_some(p.on_download, |d, f| {
                            d.child(action("video-generation-download", "Download", guard, f))
                        }))
                },
            ))
            .child(dynamic_view(
                move || read(&p.status),
                move |status| match status {
                    GenerationStatus::Failed | GenerationStatus::Blocked => {
                        let blocked = *status == GenerationStatus::Blocked;
                        let words = if blocked {
                            error.blocked_text.clone()
                        } else {
                            error.error_text.clone()
                        };
                        column(6.0)
                            .child(
                                text_bound(move || read(&words))
                                    .named("video-generation-error")
                                    .text_color(move || {
                                        if blocked {
                                            c.get().fg_muted
                                        } else {
                                            c.get().status.red.fg
                                        }
                                    }),
                            )
                            .child(
                                row(6.0)
                                    .when_some((!blocked).then(|| error.on_retry.clone()).flatten(), |d, f| {
                                        d.child(action("video-generation-retry", "Retry", guard, f))
                                    })
                                    .when_some(error.on_edit_prompt.clone(), |d, f| {
                                        d.child(action("video-generation-edit", "Edit prompt", guard, f))
                                    }),
                            )
                    }
                    _ => div(),
                },
            ))
    })
    .into_element()
}
