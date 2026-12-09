//! Page flip reader interaction.

use super::run_check::{column, note, phase, row};
use gui::component::once;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Role, Signal, div, text_bound};
use std::time::Duration;

/// One source page in reading order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PageFlipReaderPage {
    /// Stable id.
    pub id: String,
    /// Page heading.
    pub title: String,
    /// Publisher.
    pub site: String,
}
impl PageFlipReaderPage {
    /// Create a readable source.
    pub fn new(id: impl Into<String>, title: impl Into<String>, site: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            site: site.into(),
        }
    }
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct PageFlipReaderProps {
    /// pages setting.
    pub pages: Vec<PageFlipReaderPage>,
    /// read setting.
    pub read: usize,
}
impl Default for PageFlipReaderProps {
    fn default() -> Self {
        Self {
            pages: Default::default(),
            read: Default::default(),
        }
    }
}
impl PageFlipReaderProps {
    setters!(pages: Vec<PageFlipReaderPage>, read: usize);
}

/// Build the page flip reader.
pub fn page_flip_reader<M>(props: impl IntoValue<PageFlipReaderProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let read = move || p.with(|p| p.read.min(p.pages.len()));
        let before = Signal::new(0_usize);
        let _before = gui::watch(read, move |_, old| before.set(*old));
        let (at, tick) = phase(read, Duration::from_millis(700), |old, new| new > old);
        let turn = move || {
            if crate::motion::reduced() {
                1.0
            } else {
                at.get().map_or(1.0, |at| {
                    crate::motion::EASE_IN_OUT.at((tick.get().saturating_sub(at).as_secs_f32() / 0.7).min(1.0))
                })
            }
        };
        let face = move || {
            p.with(|p| {
                let page = if turn() < 0.54 {
                    p.pages.get(before.get())
                } else {
                    p.pages.get(read())
                };
                page.map_or_else(|| "Read".into(), |p| p.site.clone())
            })
        };
        let words = move || {
            p.with(|p| {
                p.pages.get(read()).map_or_else(
                    || format!("{} of {} pages read", read(), p.pages.len()),
                    |page| format!("Reading {} · {} of {}", page.title, read() + 1, p.pages.len()),
                )
            })
        };
        row()
            .named("page-flip-reader")
            .child(
                row()
                    .gap(1.0)
                    .aria_hidden(true)
                    .child(
                        div()
                            .width(36.0)
                            .height(46.0)
                            .radius(4.0)
                            .background(move || c.get().fill_active),
                    )
                    .child(
                        div()
                            .width(36.0)
                            .height(46.0)
                            .radius(4.0)
                            .background(move || c.get().fill_hover)
                            .scale_x(move || (turn() * std::f32::consts::PI).cos().abs().max(0.05))
                            .child(text_bound(face).text_size(9.0).truncate(true)),
                    ),
            )
            .child(column().child(note(words).role(Role::Status).aria_live(gui::Live::Polite)))
            .into_element()
    })
    .into_element()
}
