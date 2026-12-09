//! Suggestion fly interaction.

use super::run_check::pointer_motion;
use super::send_morph::{flight_layer, valid_bounds};
use gui::component::dynamic_view;
use gui::component::once;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bounds, Signal, div};
use gui::{Computed, Element};
use std::time::Duration;

#[derive(Clone, Debug)]
struct Flight {
    revision: u64,
    from: Bounds,
    to: Bounds,
    ms: u64,
    label: String,
}

impl PartialEq for Flight {
    fn eq(&self, other: &Self) -> bool {
        // Each revision captures one immutable flight.
        self.revision == other.revision
    }
}

impl Eq for Flight {}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct SuggestionFlyProps {
    /// from setting.
    pub from: Option<gui::Bounds>,
    /// to setting.
    pub to: Option<gui::Bounds>,
    /// text setting.
    pub text: String,
    /// prompt setting.
    pub prompt: String,
    /// duration setting.
    pub duration: u64,
    /// revision setting.
    pub revision: u64,
    /// on land setting.
    pub on_land: Option<gui::Callback<String>>,
}
impl Default for SuggestionFlyProps {
    fn default() -> Self {
        Self {
            from: Default::default(),
            to: Default::default(),
            text: "".into(),
            prompt: "".into(),
            duration: 460,
            revision: Default::default(),
            on_land: None,
        }
    }
}
impl SuggestionFlyProps {
    setters!(from: Option<gui::Bounds>, to: Option<gui::Bounds>, text: String, prompt: String, duration: u64, revision: u64);
    /// Install the on land callback.
    #[must_use]
    pub fn on_land(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_land = Some(gui::Callback::new(f));
        self
    }
}

/// Build the suggestion fly.
pub fn suggestion_fly<M>(props: impl IntoValue<SuggestionFlyProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let motion = Signal::new(None::<Flight>);
        let timer = crate::generative_ui::parts::Timer::scoped();
        let settle = move |revision, label: &str, prompt: &str| {
            if !source.now(|p| p.revision == revision) {
                return;
            }
            motion.set(None);
            let action = source.now(|p| {
                (p.text == label && p.prompt == prompt)
                    .then(|| p.on_land.clone())
                    .flatten()
            });
            if let Some(f) = action {
                let _ = f.call(prompt.to_owned());
            }
        };
        let _watch = gui::watch(
            move || p.with(|p| p.revision),
            move |revision, _| {
                timer.stop();
                let revision = *revision;
                let (request, label, prompt) = source.now(|p| (p.from.zip(p.to), p.text.clone(), p.prompt.clone()));
                let ms = source.now(|p| p.duration);
                if let Some((from, to)) = request.filter(|(a, b)| valid_bounds(*a) && valid_bounds(*b) && ms > 0)
                    && pointer_motion()
                {
                    motion.set(Some(Flight {
                        revision,
                        from,
                        to,
                        ms,
                        label: label.clone(),
                    }));
                    timer.start(Duration::from_millis(ms), move || settle(revision, &label, &prompt));
                } else {
                    settle(revision, &label, &prompt);
                }
            },
        );
        div()
            .named("suggestion-fly")
            .position(Position::Relative)
            .aria_hidden(true)
            .inert(true)
            .child(dynamic_view(
                move || motion.get(),
                |flight| {
                    flight.as_ref().map_or_else(div, |flight| {
                        let label = flight.label.clone();
                        flight_layer(flight.from, flight.to, flight.ms, move || label.clone(), false)
                    })
                },
            ))
            .into_element()
    })
    .into_element()
}
