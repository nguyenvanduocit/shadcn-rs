//! Summarize squeeze interaction.

use super::run_check::{column, note, phase, pointer_motion};
use gui::component::each;
use gui::component::once;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{div, text_bound};
use std::time::Duration;

/// Which view the host wants.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SummarizeSqueezeMode {
    /// Original document.
    #[default]
    Full,
    /// Summary points.
    Summary,
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct SummarizeSqueezeProps {
    /// paragraphs setting.
    pub paragraphs: Vec<String>,
    /// summary setting.
    pub summary: Vec<String>,
    /// mode setting.
    pub mode: SummarizeSqueezeMode,
}
impl Default for SummarizeSqueezeProps {
    fn default() -> Self {
        Self {
            paragraphs: Default::default(),
            summary: Default::default(),
            mode: Default::default(),
        }
    }
}
impl SummarizeSqueezeProps {
    setters!(paragraphs: Vec<String>, summary: Vec<String>, mode: SummarizeSqueezeMode);
}

/// Build the summarize squeeze.
pub fn summarize_squeeze<M>(props: impl IntoValue<SummarizeSqueezeProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let mode = move || p.with(|p| p.mode);
        let (at, tick) = phase(mode, Duration::from_millis(720), |_, _| true);
        let elapsed = move || {
            if crate::motion::reduced() {
                None
            } else {
                at.get().map(|at| tick.get().saturating_sub(at).as_secs_f32())
            }
        };
        let summary = move || mode() == SummarizeSqueezeMode::Summary;
        let layout = move |points: bool| {
            let visible = move || summary() == points;
            let count = move || p.with(|p| if points { p.summary.len() } else { p.paragraphs.len() });
            column()
                .height(move || if visible() { Length::Auto } else { px(0.0) })
                .overflow(Overflow::Hidden)
                .transition(move || {
                    if pointer_motion() {
                        Properties::HEIGHT
                    } else {
                        Properties::NONE
                    }
                })
                .duration_ms(380.0)
                .ease(crate::motion::EASE_OUT)
                .aria_hidden(move || !visible())
                .inert(move || !visible())
                .child(each(
                    move || (0..count()).collect::<Vec<_>>(),
                    |i| *i,
                    move |item| {
                        let i = item.key();
                        let words = move || {
                            p.with(|p| {
                                let list = if points { &p.summary } else { &p.paragraphs };
                                list.get(i).cloned().unwrap_or_default()
                            })
                        };
                        let delay = crate::generative_ui::parts::fcount(i.min(7)) * if points { 0.07 } else { 0.045 };
                        let scale = move || {
                            elapsed().map_or(if visible() { 1.0 } else { 0.0 }, |t| {
                                let phase = crate::motion::EASE_OUT.at(((t - delay) / 0.23).clamp(0.0, 1.0));
                                if visible() { phase } else { 1.0 - phase }
                            })
                        };
                        div()
                            .position(Position::Relative)
                            .padding_x(if points { 8.0 } else { 0.0 })
                            .border_left(if points { 2.0 } else { 0.0 })
                            .border_color(move || c.get().accent)
                            .scale_y(move || 0.14 + 0.86 * scale())
                            .opacity(scale)
                            .child(text_bound(words).text_color(move || c.get().fg))
                    },
                ))
        };
        column()
            .named("summarize-squeeze")
            .child(layout(false))
            .child(layout(true))
            .child(note(move || {
                if summary() {
                    "Summary".into()
                } else {
                    "Full text".into()
                }
            }))
            .into_element()
    })
    .into_element()
}
