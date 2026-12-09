//! Play a song and choose the take to extend, remix or export.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::chapter_waveform::{action, fraction, keyed, panel, quiet, row, use_chatcn, wave};
use gui::component::show;
use gui::{Bind, Callback, NamedKey, Role, div, image, text_bound};

/// Status reported by an audio generation host.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AudioStatus {
    /// Waiting for a request.
    Idle,
    /// A request is outstanding.
    Generating,
    /// Result available.
    #[default]
    Ready,
    /// The request failed.
    Error,
}

/// Audio that a host can play or export.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AudioTake {
    /// Stable take id.
    pub id: String,
    /// Display name.
    pub label: String,
    /// Duration in seconds.
    pub duration: f32,
    /// Waveform amplitudes.
    pub peaks: Vec<f32>,
    /// Host source identifier or URL.
    pub source: String,
}

#[derive(Clone, Debug, PartialEq)]
struct Cover(gui::ImageSource);
impl Eq for Cover {}

/// Arrangement of the artwork and song information.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SongCardLayout {
    /// Artwork on the left.
    #[default]
    Row,
    /// Artwork on top.
    Tile,
}

/// Inputs to [song_card].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct SongCardProps {
    /// title.
    pub title: String,
    /// tags.
    pub tags: Vec<String>,
    /// cover.
    pub cover: Option<gui::ImageSource>,
    /// cover alt.
    pub cover_alt: String,
    /// takes.
    pub takes: Vec<AudioTake>,
    /// take.
    pub take: Bind<Option<String>>,
    /// status.
    pub status: AudioStatus,
    /// progress.
    pub progress: f32,
    /// error.
    pub error: Option<String>,
    /// on retry.
    pub on_retry: Option<Callback<()>>,
    /// on extend.
    pub on_extend: Option<Callback<String>>,
    /// on remix.
    pub on_remix: Option<Callback<String>>,
    /// on download.
    pub on_download: Option<Callback<String>>,
    /// on play.
    pub on_play: Option<Callback<String>>,
    /// playing.
    pub playing: Option<String>,
    /// position.
    pub position: f32,
    /// layout.
    pub layout: SongCardLayout,
    /// disabled.
    pub disabled: bool,
}

impl Default for SongCardProps {
    fn default() -> Self {
        Self {
            title: Default::default(),
            tags: Default::default(),
            cover: Default::default(),
            cover_alt: Default::default(),
            takes: Default::default(),
            take: Default::default(),
            status: Default::default(),
            progress: Default::default(),
            error: Default::default(),
            on_retry: Default::default(),
            on_extend: Default::default(),
            on_remix: Default::default(),
            on_download: Default::default(),
            on_play: Default::default(),
            playing: Default::default(),
            position: Default::default(),
            layout: Default::default(),
            disabled: Default::default(),
        }
    }
}

impl SongCardProps {
    /// Sets title.
    #[must_use]
    pub fn title(mut self, value: String) -> Self {
        self.title = value;
        self
    }

    /// Sets tags.
    #[must_use]
    pub fn tags(mut self, value: Vec<String>) -> Self {
        self.tags = value;
        self
    }

    /// Sets cover.
    #[must_use]
    pub fn cover(mut self, value: Option<gui::ImageSource>) -> Self {
        self.cover = value;
        self
    }

    /// Sets cover alt.
    #[must_use]
    pub fn cover_alt(mut self, value: String) -> Self {
        self.cover_alt = value;
        self
    }

    /// Sets takes.
    #[must_use]
    pub fn takes(mut self, value: Vec<AudioTake>) -> Self {
        self.takes = value;
        self
    }

    /// Sets take.
    #[must_use]
    pub fn take(mut self, value: Bind<Option<String>>) -> Self {
        self.take = value;
        self
    }

    /// Sets status.
    #[must_use]
    pub fn status(mut self, value: AudioStatus) -> Self {
        self.status = value;
        self
    }

    /// Sets progress.
    #[must_use]
    pub fn progress(mut self, value: f32) -> Self {
        self.progress = value;
        self
    }

    /// Sets error.
    #[must_use]
    pub fn error(mut self, value: Option<String>) -> Self {
        self.error = value;
        self
    }

    /// Installs the on retry handler.
    #[must_use]
    pub fn on_retry(mut self, handler: impl Fn(()) + 'static) -> Self {
        self.on_retry = Some(Callback::new(handler));
        self
    }

    /// Installs the on extend handler.
    #[must_use]
    pub fn on_extend(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_extend = Some(Callback::new(handler));
        self
    }

    /// Installs the on remix handler.
    #[must_use]
    pub fn on_remix(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_remix = Some(Callback::new(handler));
        self
    }

    /// Installs the on download handler.
    #[must_use]
    pub fn on_download(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_download = Some(Callback::new(handler));
        self
    }

    /// Installs the on play handler.
    #[must_use]
    pub fn on_play(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_play = Some(Callback::new(handler));
        self
    }

    /// Sets playing.
    #[must_use]
    pub fn playing(mut self, value: Option<String>) -> Self {
        self.playing = value;
        self
    }

    /// Sets position.
    #[must_use]
    pub fn position(mut self, value: f32) -> Self {
        self.position = value;
        self
    }

    /// Sets layout.
    #[must_use]
    pub fn layout(mut self, value: SongCardLayout) -> Self {
        self.layout = value;
        self
    }

    /// Sets disabled.
    #[must_use]
    pub fn disabled(mut self, value: bool) -> Self {
        self.disabled = value;
        self
    }
}

/// Play a song and choose the take to extend, remix or export.
pub fn song_card<M>(props: impl IntoValue<SongCardProps, M>) -> Element {
    let props: Value<SongCardProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let take = once::use_model(data.with_untracked(|p| p.take.clone()));
        let current = Computed::new(move || {
            data.with(|p| {
                let id = take.get().flatten();
                p.takes
                    .iter()
                    .find(|t| id.as_ref() == Some(&t.id))
                    .or_else(|| p.takes.first())
                    .cloned()
            })
        });
        let off = move || data.with(|p| p.disabled || p.status != AudioStatus::Ready) || current.with(Option::is_none);
        let operations: [(_, _, fn(&SongCardProps) -> &Option<Callback<String>>); 3] = [
            ("song-card-extend", "Extend", |p| &p.on_extend),
            ("song-card-remix", "Remix", |p| &p.on_remix),
            ("song-card-download", "Download", |p| &p.on_download),
        ];
        panel(c, "song-card")
            .padding(12.0)
            .gap(8.0)
            .aria_busy(move || data.with(|p| p.status == AudioStatus::Generating))
            .child(
                row(10.0)
                    .flex_direction(move || {
                        if data.with(|p| p.layout == SongCardLayout::Tile) {
                            FlexDirection::Column
                        } else {
                            FlexDirection::Row
                        }
                    })
                    .child(show(
                        move || data.with(|p| p.cover.is_some()),
                        move || {
                            div().child(gui::component::dynamic_view(
                                move || data.with(|p| p.cover.clone().map(Cover)),
                                move |cover| {
                                    cover.as_ref().map(|source| {
                                        div()
                                            .role(Role::Image)
                                            .aria_label(move || Some(data.with(|p| p.cover_alt.clone())))
                                            .child(image(source.0.clone()).width(72.0).height(72.0))
                                    })
                                },
                            ))
                        },
                    ))
                    .child(action(
                        "song-card-play",
                        move || {
                            data.with(|p| {
                                format!(
                                    "{} {}",
                                    if current.with(|t| t.as_ref().is_some_and(|t| p.playing.as_ref() == Some(&t.id))) {
                                        "Pause"
                                    } else {
                                        "Play"
                                    },
                                    p.title
                                )
                            })
                        },
                        move || off() || data.with(|p| p.on_play.is_none()),
                        move || {
                            source.now(|p| {
                                if !p.disabled
                                    && p.status == AudioStatus::Ready
                                    && let (Some(t), Some(play)) = (current.get_untracked(), &p.on_play)
                                {
                                    play.call(t.id);
                                }
                            })
                        },
                    ))
                    .child(
                        div()
                            .child(text_bound(move || data.with(|p| p.title.clone())))
                            .child(quiet(c, move || data.with(|p| p.tags.join(" · ")))),
                    ),
            )
            .child(show(
                move || data.with(|p| p.status == AudioStatus::Generating),
                move || {
                    div().child(text_bound(move || {
                        data.with(|p| format!("Composing… {:.0}%", fraction(p.progress, 1.0) * 100.0))
                    }))
                },
            ))
            .child(show(
                move || data.with(|p| p.status == AudioStatus::Error),
                move || {
                    row(8.0)
                        .role(Role::Alert)
                        .child(text_bound(move || {
                            data.with(|p| {
                                p.error
                                    .clone()
                                    .unwrap_or_else(|| "Composition failed. Nothing was charged.".into())
                            })
                        }))
                        .child(action(
                            "song-card-retry",
                            || "Retry".into(),
                            move || data.with(|p| p.disabled || p.on_retry.is_none()),
                            move || {
                                source.now(|p| {
                                    if !p.disabled
                                        && let Some(retry) = &p.on_retry
                                    {
                                        retry.call(());
                                    }
                                })
                            },
                        ))
                },
            ))
            .child(wave(
                move || current.with(|t| t.as_ref().map(|t| t.peaks.clone()).unwrap_or_default()),
                move || {
                    current.with(|t| {
                        t.as_ref()
                            .map_or(0.0, |t| fraction(data.with(|p| p.position), t.duration))
                    })
                },
            ))
            .child(
                row(6.0)
                    .role(Role::RadioGroup)
                    .aria_label(Some("Song takes".into()))
                    .child(keyed(
                        move || data.with(|p| p.takes.clone()),
                        |t| t.id.clone(),
                        move |_, item| {
                            action(
                                "song-card-take",
                                move || item.with(|t| format!("{} · {:.0} s", t.label, t.duration)),
                                off,
                                move || take.set(Some(item.with_untracked(|t| t.id.clone()))),
                            )
                            .role(Role::RadioButton)
                            .aria_selected(move || {
                                Some(current.with(|v| {
                                    v.as_ref()
                                        .is_some_and(|v| v.id == item.with_untracked(|t| t.id.clone()))
                                }))
                            })
                            .on_key_down(move |ev| {
                                let back = ev.is(NamedKey::ArrowLeft);
                                if gui::untrack(off) || (!back && !ev.is(NamedKey::ArrowRight)) {
                                    return false;
                                }
                                let next = data.with_untracked(|p| {
                                    let id = item.with_untracked(|t| t.id.clone());
                                    let i = p.takes.iter().position(|t| t.id == id)?;
                                    let at = if back {
                                        i.checked_sub(1).unwrap_or(p.takes.len().saturating_sub(1))
                                    } else {
                                        i.saturating_add(1) % p.takes.len()
                                    };
                                    p.takes.get(at).map(|t| t.id.clone())
                                });
                                if let Some(next) = next {
                                    take.set(Some(next));
                                }
                                true
                            })
                        },
                    )),
            )
            .child(row(6.0).children(operations.map(|(name, label, callback)| {
                show(
                    move || data.with(|p| callback(p).is_some()),
                    move || {
                        action(
                            name,
                            move || label.into(),
                            off,
                            move || {
                                source.now(|p| {
                                    if !p.disabled
                                        && p.status == AudioStatus::Ready
                                        && let (Some(t), Some(call)) = (current.get_untracked(), callback(p))
                                    {
                                        call.call(t.id);
                                    }
                                })
                            },
                        )
                    },
                )
            })))
    })
    .into_element()
}
