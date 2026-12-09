//! Remember flight interaction.

use super::run_check::{icon_mark, pointer_motion, row};
use super::send_morph::{flight_layer, valid_bounds};
use crate::generative_ui::parts::Timer;
use gui::component::once;
use gui::component::{dynamic_view, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bounds, Icon, Signal, div, text_bound};
use gui::{Computed, Element};
use std::time::Duration;

/// A completed save, identified independently from equal text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RememberFlightMemory {
    /// Save id.
    pub id: String,
    /// Fact that was saved.
    pub text: String,
}
impl RememberFlightMemory {
    setters!(id:String,text:String);
}
#[derive(Clone, Debug)]
struct MemoryFlight {
    id: u64,
    from: Bounds,
    to: Bounds,
    text: String,
}

impl PartialEq for MemoryFlight {
    fn eq(&self, other: &Self) -> bool {
        // Each revision captures one immutable flight.
        self.id == other.id
    }
}

impl Eq for MemoryFlight {}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct RememberFlightProps {
    /// count setting.
    pub count: u64,
    /// saved setting.
    pub saved: Option<RememberFlightMemory>,
    /// label setting.
    pub label: String,
    /// show ms setting.
    pub show_ms: u64,
    /// from setting.
    pub from: Option<gui::Bounds>,
    /// to setting.
    pub to: Option<gui::Bounds>,
    /// revision setting.
    pub revision: u64,
    /// text setting.
    pub text: String,
    /// on land setting.
    pub on_land: Option<gui::Callback<String>>,
    /// on open setting.
    pub on_open: Option<gui::Callback<()>>,
}
impl Default for RememberFlightProps {
    fn default() -> Self {
        Self {
            count: Default::default(),
            saved: Default::default(),
            label: "Memory".into(),
            show_ms: 2400,
            from: Default::default(),
            to: Default::default(),
            revision: Default::default(),
            text: "".into(),
            on_land: None,
            on_open: None,
        }
    }
}
impl RememberFlightProps {
    setters!(count: u64, saved: Option<RememberFlightMemory>, label: String, show_ms: u64, from: Option<gui::Bounds>, to: Option<gui::Bounds>, revision: u64, text: String);
    /// Install the on land callback.
    #[must_use]
    pub fn on_land(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_land = Some(gui::Callback::new(f));
        self
    }
    /// Install the on open callback.
    #[must_use]
    pub fn on_open(mut self, f: impl Fn() + 'static) -> Self {
        self.on_open = Some(gui::Callback::new(move |()| f()));
        self
    }
}

/// Build the remember flight.
pub fn remember_flight<M>(props: impl IntoValue<RememberFlightProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let receipt = Signal::new(None::<RememberFlightMemory>);
        let flight = Signal::new(None::<MemoryFlight>);
        let receipt_timer = Timer::scoped();
        let flight_timer = Timer::scoped();
        let _saved = gui::watch(
            move || p.with(|p| p.saved.as_ref().map(|s| s.id.clone())),
            move |id, _| {
                receipt_timer.stop();
                if id.is_none() {
                    receipt.set(None);
                    return;
                }
                receipt.set(source.now(|p| p.saved.clone()));
                receipt_timer.start(Duration::from_millis(source.now(|p| p.show_ms)), move || {
                    receipt.set(None)
                });
            },
        );
        let land = move |id: u64, text: &str| {
            if source.now(|p| p.revision != id) {
                return;
            }
            flight.set(None);
            if let Some(f) = source.now(|p| (p.text == text).then(|| p.on_land.clone()).flatten()) {
                let _ = f.call(text.to_owned());
            }
        };
        let _fly = gui::watch(
            move || p.with(|p| p.revision),
            move |id, _| {
                flight_timer.stop();
                let id = *id;
                let (geometry, text) = source.now(|p| (p.from.zip(p.to), p.text.clone()));
                if let Some((from, to)) = geometry.filter(|(a, b)| valid_bounds(*a) && valid_bounds(*b))
                    && pointer_motion()
                {
                    flight.set(Some(MemoryFlight {
                        id,
                        from,
                        to,
                        text: text.clone(),
                    }));
                    flight_timer.start(Duration::from_millis(620), move || land(id, &text));
                } else {
                    land(id, &text);
                }
            },
        );
        let words = move || {
            p.with(|p| {
                receipt.with(|saved| {
                    saved.as_ref().map_or_else(
                        || format!("{} · {}", p.label, p.count),
                        |s| format!("Saved to memory: {}", s.text),
                    )
                })
            })
        };
        div()
            .named("remember-flight")
            .position(Position::Relative)
            .child(
                shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                    .named("remember-flight-button")
                    .aria_label(words)
                    .background(move || {
                        if receipt.get().is_some() {
                            c.get().status.purple.bg
                        } else {
                            c.get().card
                        }
                    })
                    .child(
                        row()
                            .child(icon_mark(Icon::Brain, 16.0))
                            .child(text_bound(words).truncate(true)),
                    )
                    .on_click(move |_| {
                        if let Some(f) = source.now(|p| p.on_open.clone()) {
                            let _ = f.call(());
                        }
                    }),
            )
            .child(show(
                move || receipt.get().is_some(),
                move || crate::agents::parts::announcer("remember-flight-saved", move || Some(words())),
            ))
            .child(dynamic_view(
                move || flight.get(),
                |flight| {
                    flight.as_ref().map_or_else(div, |flight| {
                        let text = flight.text.clone();
                        flight_layer(flight.from, flight.to, 620, move || text.clone(), false)
                    })
                },
            ))
            .into_element()
    })
    .into_element()
}
