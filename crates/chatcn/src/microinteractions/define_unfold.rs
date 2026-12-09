//! Define unfold interaction.

use super::run_check::{button, column, note, pointer_motion};
use super::swipe_reply::MicrointeractionContent;
use gui::component::once;
use gui::component::{dynamic_view, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{FocusHandle, Key, NamedKey, Role, Signal, div};

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct DefineUnfoldProps {
    /// term setting.
    pub term: String,
    /// children setting.
    pub children: Option<MicrointeractionContent>,
    /// source label setting.
    pub source_label: String,
    /// open setting.
    pub open: Option<bool>,
    /// on open change setting.
    pub on_open_change: Option<gui::Callback<bool>>,
}
impl Default for DefineUnfoldProps {
    fn default() -> Self {
        Self {
            term: "Term".into(),
            children: Default::default(),
            source_label: "".into(),
            open: Default::default(),
            on_open_change: None,
        }
    }
}
impl DefineUnfoldProps {
    /// Set the source shown below the definition.
    #[must_use]
    pub fn source(self, source: impl Into<String>) -> Self {
        self.source_label(source.into())
    }

    setters!(term: String, children: Option<MicrointeractionContent>, source_label: String, open: Option<bool>);
    /// Install the on open change callback.
    #[must_use]
    pub fn on_open_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_open_change = Some(gui::Callback::new(f));
        self
    }
}

/// Build the define unfold.
pub fn define_unfold<M>(props: impl IntoValue<DefineUnfoldProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let focus = FocusHandle::new();
        let over = Signal::new(false);
        let focus_open = Signal::new(false);
        let dismissed = Signal::new(false);
        let local = move || (over.get() || focus_open.get()) && !dismissed.get();
        let open = move || p.with(|p| p.open).unwrap_or_else(local);
        let tell = move |next: bool| {
            if let Some(f) = source.now(|p| p.on_open_change.clone()) {
                let _ = f.call(next);
            }
        };
        let _focus = gui::watch(
            move || focus.is_focused(),
            move |next, _| {
                if *next {
                    if gui::focus::modality() == gui::focus::Modality::Keyboard {
                        dismissed.set(false);
                        focus_open.set(true);
                    }
                } else {
                    focus_open.set(false);
                    if !over.get_untracked() {
                        dismissed.set(false);
                    }
                }
            },
        );
        let _intent = gui::watch(local, move |next, _| tell(*next));
        let region = gui::NodeRef::new();
        column()
            .named("define-unfold")
            .align_items(Align::Start)
            .gap(4.0)
            .on_hover(move |inside| {
                over.set(inside);
                if !inside && !focus_open.get_untracked() {
                    dismissed.set(false);
                }
            })
            .child(
                button(
                    "define-unfold-term",
                    move || p.with(|p| p.term.clone()),
                    move || {
                        if p.with(|p| p.open.is_some()) {
                            tell(!open());
                        } else if open() {
                            dismissed.set(true);
                        } else {
                            focus_open.set(true);
                            dismissed.set(false);
                        }
                    },
                )
                .track_focus(focus)
                .controls(region)
                .aria_expanded(move || Some(open()))
                .on_key_down(move |e| {
                    if e.key == Key::Named(NamedKey::Escape) && open() {
                        if p.with(|p| p.open.is_some()) {
                            tell(false);
                        } else {
                            dismissed.set(true);
                        }
                        true
                    } else {
                        false
                    }
                })
                .child(
                    div()
                        .aria_hidden(true)
                        .inert(true)
                        .height(1.0)
                        .width(move || pct(if open() { 100.0 } else { 20.0 }))
                        .background(move || c.get().accent)
                        .transition(move || {
                            if pointer_motion() {
                                Properties::WIDTH
                            } else {
                                Properties::NONE
                            }
                        })
                        .duration_ms(220.0),
                ),
            )
            .child(show(open, move || {
                column()
                    .named("define-unfold-note")
                    .node_ref(region)
                    .role(Role::Note)
                    .aria_label(move || p.with(|p| format!("Definition of {}", p.term)))
                    .padding(10.0)
                    .border(1.0)
                    .border_color(move || c.get().border)
                    .radius(move || c.get().radius.md)
                    .background(move || c.get().card)
                    .animation(move || pointer_motion().then(|| crate::motion::enter(0.2)))
                    .exit_animation(move || pointer_motion().then(|| crate::motion::exit(0.15)))
                    .child(dynamic_view(
                        move || p.with(|p| p.children.clone()),
                        |content| div().child(content.map(|body| body.render())),
                    ))
                    .child(show(
                        move || p.with(|p| !p.source_label.is_empty()),
                        move || {
                            note(move || p.with(|p| p.source_label.clone()))
                                .animation(move || pointer_motion().then(|| crate::motion::fade_in(0.3).delay(0.12)))
                        },
                    ))
            }))
            .into_element()
    })
    .into_element()
}
