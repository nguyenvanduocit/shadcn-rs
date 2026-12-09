//! Focus reader interaction.

use super::run_check::{column, note, phase};
use gui::component::once;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Key, NamedKey, Role, Signal, div, text_bound};
use std::time::Duration;

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct FocusReaderProps {
    /// text setting.
    pub text: String,
    /// index setting.
    pub index: Option<usize>,
    /// default index setting.
    pub default_index: usize,
    /// on index change setting.
    pub on_index_change: Option<gui::Callback<usize>>,
    /// sentence ms setting.
    pub sentence_ms: Option<u64>,
}
impl Default for FocusReaderProps {
    fn default() -> Self {
        Self {
            text: "".into(),
            index: Default::default(),
            default_index: Default::default(),
            on_index_change: None,
            sentence_ms: Default::default(),
        }
    }
}
impl FocusReaderProps {
    setters!(text: String, index: Option<usize>, default_index: usize, sentence_ms: Option<u64>);
    /// Install the on index change callback.
    #[must_use]
    pub fn on_index_change(mut self, f: impl Fn(usize) + 'static) -> Self {
        self.on_index_change = Some(gui::Callback::new(f));
        self
    }
}

/// Build the focus reader.
pub fn focus_reader<M>(props: impl IntoValue<FocusReaderProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let body = Computed::new(move || {
            p.with(|p| {
                crate::conversation::read_aloud_sentences(&p.text)
                    .into_iter()
                    .enumerate()
                    .collect::<Vec<_>>()
            })
        });
        let own = Signal::new(gui::untrack(move || p.with(|p| p.default_index)));
        let index = move || {
            p.with(|p| p.index)
                .unwrap_or_else(|| own.get())
                .min(body.with(Vec::len).saturating_sub(1))
        };
        let locked = crate::evals::scores_parts::OnePress::new(index);
        let choose = move |next: usize| {
            if body.with(Vec::is_empty) {
                return;
            }
            let next = next.min(body.with(Vec::len).saturating_sub(1));
            let (controlled, changed) = source.now(|p| (p.index.is_some(), p.on_index_change.clone()));
            if next == index() {
                return;
            }
            locked.run(|| {
                if !controlled {
                    own.set(next);
                }
                if let Some(f) = changed {
                    let _ = f.call(next);
                }
            });
        };
        let voice = move || p.with(|p| p.sentence_ms.filter(|ms| *ms > 0));
        let elapsed = Signal::new(gui::clock::current_time());
        let timer = crate::generative_ui::parts::Timer::scoped();
        let swept = Signal::new(false);
        let reset = move |duration: Option<u64>| {
            timer.stop();
            elapsed.set(gui::clock::current_time());
            swept.set(false);
            if let Some(ms) = duration {
                timer.start(Duration::from_millis(ms), move || swept.set(true));
            }
        };
        let initial = reset.clone();
        gui::component::on_mounted(move || initial(voice()));
        let _speech = gui::watch(move || (index(), voice()), move |next, _| reset(next.1));
        let ticks = crate::agents::parts::use_now(Duration::from_millis(32), move || {
            voice().is_some() && !swept.get() && !crate::motion::reduced()
        });
        let progress = move || {
            voice().filter(|_| !crate::motion::reduced()).map_or(0.0, |ms| {
                if swept.get() {
                    1.0
                } else {
                    (ticks.get().saturating_sub(elapsed.get()).as_secs_f32() / Duration::from_millis(ms).as_secs_f32())
                        .clamp(0.0, 1.0)
                }
            })
        };
        let (begin, tick) = phase(index, Duration::from_millis(300), |_, _| true);
        let animate = move || {
            begin.get().filter(|_| !crate::motion::reduced()).map_or(1.0, |t| {
                crate::motion::EASE_OUT.at((tick.get().saturating_sub(t).as_secs_f32() / 0.3).clamp(0.0, 1.0))
            })
        };
        column()
            .named("focus-reader")
            .focusable()
            .role(Role::Region)
            .aria_label("Focus reader")
            .on_key_down(move |e| {
                let at = index();
                match &e.key {
                    Key::Named(NamedKey::ArrowDown | NamedKey::ArrowRight) => choose(at.saturating_add(1)),
                    Key::Named(NamedKey::ArrowUp | NamedKey::ArrowLeft) => choose(at.saturating_sub(1)),
                    Key::Character(ch) if ch.eq_ignore_ascii_case("j") => choose(at.saturating_add(1)),
                    Key::Character(ch) if ch.eq_ignore_ascii_case("k") => choose(at.saturating_sub(1)),
                    _ => return false,
                }
                true
            })
            .child(
                note(move || {
                    if body.with(Vec::is_empty) {
                        "No sentences".into()
                    } else {
                        format!("Sentence {} of {}", index() + 1, body.with(Vec::len))
                    }
                })
                .role(Role::Status)
                .aria_live(gui::Live::Polite),
            )
            .child(crate::commerce::parts::windowed(
                48.0,
                336.0,
                body,
                |(i, _)| i.to_string(),
                move |item| {
                    let current = move || item.with(|(i, _)| *i == index());
                    div()
                        .named("focus-reader-sentence")
                        .position(Position::Relative)
                        .padding(8.0)
                        .padding_left(14.0)
                        .aria_current(move || current().then_some(gui::AriaCurrent::True))
                        .on_click(move |_| choose(item.with(|x| x.0)))
                        .text_color(move || if current() { c.get().fg } else { c.get().fg_muted })
                        .child(
                            div()
                                .aria_hidden(true)
                                .inert(true)
                                .position(Position::Absolute)
                                .left(1.0)
                                .top(4.0)
                                .bottom(4.0)
                                .width(2.0)
                                .background(move || c.get().accent)
                                .opacity(move || if current() { animate() } else { 0.0 }),
                        )
                        .child(
                            div()
                                .position(Position::Absolute)
                                .aria_hidden(true)
                                .inert(true)
                                .left(8.0)
                                .top(4.0)
                                .bottom(4.0)
                                .width(move || pct(if current() { progress() * 95.0 } else { 0.0 }))
                                .background(move || c.get().status.blue.bg),
                        )
                        .child(text_bound(move || item.with(|x| x.1.clone())).position(Position::Relative))
                },
            ))
            .into_element()
    })
    .into_element()
}
