//! Artifact expand interaction.

use super::run_check::{button, column, note, pointer_motion};
use super::swipe_reply::MicrointeractionContent;
use gui::component::once;
use gui::component::{dynamic_view, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{FocusHandle, Key, NamedKey, Role, Signal, div, text_bound};
use std::time::Duration;

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct ArtifactExpandProps {
    /// title setting.
    pub title: String,
    /// kind setting.
    pub kind: String,
    /// open setting.
    pub open: Option<bool>,
    /// default open setting.
    pub default_open: bool,
    /// on open change setting.
    pub on_open_change: Option<gui::Callback<bool>>,
    /// preview setting.
    pub preview: Option<MicrointeractionContent>,
    /// children setting.
    pub children: Option<MicrointeractionContent>,
}
impl Default for ArtifactExpandProps {
    fn default() -> Self {
        Self {
            title: "Artifact".into(),
            kind: "".into(),
            open: Default::default(),
            default_open: Default::default(),
            on_open_change: None,
            preview: Default::default(),
            children: Default::default(),
        }
    }
}
impl ArtifactExpandProps {
    setters!(title: String, kind: String, open: Option<bool>, default_open: bool, preview: Option<MicrointeractionContent>, children: Option<MicrointeractionContent>);
    /// Install the on open change callback.
    #[must_use]
    pub fn on_open_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_open_change = Some(gui::Callback::new(f));
        self
    }
}

/// Build the artifact expand.
pub fn artifact_expand<M>(props: impl IntoValue<ArtifactExpandProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let local = once::use_model(gui::Bind::default_value(gui::untrack(move || {
            p.with(|x| x.default_open)
        })));
        let open = move || p.with(|x| x.open).unwrap_or_else(|| local.get().unwrap_or(false));
        let request = move |next: bool| {
            let (controlled, callback) = source.now(|x| (x.open, x.on_open_change.clone()));
            if controlled.unwrap_or_else(|| local.get_untracked().unwrap_or(false)) == next {
                return;
            }
            if controlled.is_none() {
                local.set(next);
            }
            if let Some(f) = callback {
                let _ = f.call(next);
            }
        };
        let trigger = FocusHandle::new();
        let close = FocusHandle::new();
        let card = Signal::new(None::<gui::Bounds>);
        let panel = Signal::new(None::<gui::Bounds>);
        let region = gui::NodeRef::new();
        let guard = crate::evals::scores_parts::OnePress::new(open);
        let update = move |next| guard.run(|| request(next));
        let (start, tick) = super::run_check::phase(open, Duration::from_millis(460), |_, next| *next);
        let amount = move || {
            if crate::motion::reduced() {
                return 0.0;
            }
            start.get().map_or(0.0, |at| {
                1.0 - crate::motion::EASE_OUT.at((tick.get().saturating_sub(at).as_secs_f32() / 0.46).clamp(0.0, 1.0))
            })
        };
        let _focus = gui::watch(open, move |next, _| {
            if !*next {
                trigger.focus();
            }
        });
        column()
            .named("artifact-expand")
            .position(Position::Relative)
            .child(
                button(
                    "artifact-expand-card",
                    move || p.with(|x| x.title.clone()),
                    move || update(true),
                )
                .track_focus(trigger)
                .controls(region)
                .aria_expanded(move || Some(open()))
                .aria_description(move || p.with(|x| x.kind.clone()))
                .on_measured(move |gui::Placed { bounds: b, .. }| card.set(Some(*b))),
            )
            .child(
                div()
                    .aria_hidden(true)
                    .inert(true)
                    .child(note(move || p.with(|x| x.kind.clone())))
                    .child(dynamic_view(
                        move || p.with(|x| x.preview.clone()),
                        |preview| div().child(preview.map(|x| x.render())),
                    )),
            )
            .child(show(open, move || {
                let delta = move || {
                    card.get().zip(panel.get()).map_or((0.0, 0.0, 1.0), |(a, b)| {
                        (
                            a.x + a.width / 2.0 - b.x - b.width / 2.0,
                            a.y + a.height / 2.0 - b.y - b.height / 2.0,
                            (a.width / b.width.max(1.0))
                                .min(a.height / b.height.max(1.0))
                                .clamp(0.1, 1.0),
                        )
                    })
                };
                let focused = Signal::new(false);
                column()
                    .named("artifact-expand-panel")
                    .node_ref(region)
                    .role(Role::Dialog)
                    .aria_label(move || p.with(|x| x.title.clone()))
                    .position(Position::Absolute)
                    .right(0.0)
                    .top(0.0)
                    .min_width(260.0)
                    .max_width(pct(100.0))
                    .padding(12.0)
                    .border(1.0)
                    .border_color(move || c.get().border)
                    .radius(move || c.get().radius.lg)
                    .background(move || c.get().card)
                    .translate_x(move || gui::style::Calc::px(delta().0 * amount()))
                    .translate_y(move || gui::style::Calc::px(delta().1 * amount()))
                    .scale(move || 1.0 - (1.0 - delta().2) * amount())
                    .on_measured(move |gui::Placed { bounds: b, .. }| {
                        panel.set(Some(*b));
                        if !focused.get_untracked() {
                            focused.set(true);
                            close.focus();
                        }
                    })
                    .on_key_down(move |event| {
                        if event.key == Key::Named(NamedKey::Escape) {
                            if !event.repeat {
                                update(false);
                            }
                            true
                        } else {
                            false
                        }
                    })
                    .exit_animation(move || {
                        pointer_motion().then(|| {
                            let (x, y, scale) = delta();
                            gui::Animation::new(
                                vec![gui::motion::Keyframe::new(
                                    1.0,
                                    gui::motion::Pose::default()
                                        .translate_x(Some(gui::style::Calc::px(x)))
                                        .translate_y(Some(gui::style::Calc::px(y)))
                                        .scale(Some(scale))
                                        .opacity(Some(0.0)),
                                )],
                                0.345,
                                crate::motion::EASE_OUT,
                            )
                        })
                    })
                    .child(
                        super::run_check::row()
                            .child(
                                text_bound(move || p.with(|x| x.title.clone()))
                                    .font_weight(650)
                                    .flex_grow(1.0),
                            )
                            .child(
                                button("artifact-expand-close", || "Close".into(), move || update(false))
                                    .track_focus(close),
                            ),
                    )
                    .child(dynamic_view(
                        move || p.with(|x| x.children.clone()),
                        |content| div().child(content.map(|x| x.render())),
                    ))
            }))
            .into_element()
    })
    .into_element()
}
