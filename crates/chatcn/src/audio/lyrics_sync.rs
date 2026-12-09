//! Read the lyrics in time with playback.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::chapter_waveform::{action, panel, use_chatcn, window_in};
use gui::{Callback, Live, Signal, div, text_bound};

/// One timed word.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LyricsSyncWord {
    /// Start time in seconds.
    pub start: f32,
    /// End time in seconds.
    pub end: f32,
    /// Display text.
    pub text: String,
}

/// A timed line of lyrics.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LyricsSyncLine {
    /// Start time in seconds.
    pub start: f32,
    /// End time in seconds.
    pub end: f32,
    /// Plain lyric.
    pub text: String,
    /// Optional word timings.
    pub words: Vec<LyricsSyncWord>,
    /// Optional song section.
    pub section: Option<String>,
}

/// Inputs to [lyrics_sync].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct LyricsSyncProps {
    /// lines.
    pub lines: Vec<LyricsSyncLine>,
    /// current time.
    pub current_time: f32,
    /// height.
    pub height: f32,
    /// on seek.
    pub on_seek: Option<Callback<f32>>,
}

impl Default for LyricsSyncProps {
    fn default() -> Self {
        Self {
            lines: Default::default(),
            current_time: Default::default(),
            height: 360.0,
            on_seek: Default::default(),
        }
    }
}

impl LyricsSyncProps {
    /// Sets lines.
    #[must_use]
    pub fn lines(mut self, value: Vec<LyricsSyncLine>) -> Self {
        self.lines = value;
        self
    }

    /// Sets current time.
    #[must_use]
    pub fn current_time(mut self, value: f32) -> Self {
        self.current_time = value;
        self
    }

    /// Sets height.
    #[must_use]
    pub fn height(mut self, value: f32) -> Self {
        self.height = value;
        self
    }

    /// Installs the on seek handler.
    #[must_use]
    pub fn on_seek(mut self, handler: impl Fn(f32) + 'static) -> Self {
        self.on_seek = Some(Callback::new(handler));
        self
    }
}

/// Read the lyrics in time with playback.
pub fn lyrics_sync<M>(props: impl IntoValue<LyricsSyncProps, M>) -> Element {
    let props: Value<LyricsSyncProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let lines = Computed::new(move || data.with(|p| p.lines.clone()));
        let current = Computed::new(move || {
            data.with(|p| {
                p.lines
                    .iter()
                    .find(|line| (line.start..line.end).contains(&p.current_time))
                    .cloned()
            })
        });
        let following = Signal::new(true);
        let viewport = gui::list::ListState::new(38.0);
        viewport.fit_rows(Some(360.0));
        let follow = move || {
            current.with(|line| {
                line.as_ref()
                    .and_then(|line| lines.with(|all| all.iter().position(|candidate| candidate == line)))
                    .and_then(|index| u64::try_from(index).ok())
            })
        };
        gui::watch(follow, move |index, _| {
            if following.get_untracked()
                && let Some(index) = *index
            {
                viewport.scroll_to_row(index);
            }
        });
        gui::component::on_mounted(move || {
            if let Some(index) = gui::untrack(follow) {
                viewport.scroll_to_row(index);
            }
        });
        let displayed = Computed::new(move || current.with(|line| line.as_ref().map(|line| line.text.clone())));
        panel(c, "lyrics-sync")
            .padding(12.0)
            .gap(8.0)
            .child(div().aria_live(Live::Polite).child(text_bound(move || {
                displayed.get().unwrap_or_else(|| {
                    if lines.with(Vec::is_empty) {
                        "No synced lyrics".into()
                    } else {
                        "Instrumental".into()
                    }
                })
            })))
            .child(
                text_bound(move || {
                    if !following.get() {
                        return String::new();
                    }
                    let at = data.with(|p| p.current_time);
                    current.with(|line| {
                        line.as_ref()
                            .and_then(|line| line.words.iter().find(|word| (word.start..word.end).contains(&at)))
                            .map_or_else(String::new, |word| word.text.clone())
                    })
                })
                .text_color(move || c.get().primary),
            )
            .child(
                window_in(
                    viewport,
                    lines,
                    |line| line.start.to_bits().to_string(),
                    move |line| {
                        div()
                            .aria_current(move || {
                                (current.get().as_ref() == Some(&line.get())).then_some(gui::AriaCurrent::True)
                            })
                            .child(action(
                                "lyrics-sync-line",
                                move || line.with(|line| format!("{:.1} s   {}", line.start, line.text)),
                                move || data.with(|p| p.on_seek.is_none()),
                                move || {
                                    source.now(|p| {
                                        if let Some(seek) = &p.on_seek {
                                            seek.call(line.with_untracked(|line| line.start));
                                        }
                                    })
                                },
                            ))
                    },
                )
                .max_height(move || data.with(|p| p.height.max(0.0)))
                .on_wheel(move |_| {
                    following.set(false);
                    false
                }),
            )
            .child(gui::component::show(
                move || !following.get(),
                move || {
                    action(
                        "lyrics-sync-follow",
                        || "Follow playback".into(),
                        || false,
                        move || {
                            following.set(true);
                            if let Some(index) = gui::untrack(follow) {
                                viewport.scroll_to_row(index);
                            }
                        },
                    )
                },
            ))
    })
    .into_element()
}
