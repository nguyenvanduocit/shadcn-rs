//! Drop refuse interaction.

use super::run_check::{button, column, note, pointer_motion, row};
use crate::composer::{ComposerFile, FileDrop, FileRules};
use gui::component::once;
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Role, Signal, TextField, div, text_input};
use std::time::Duration;

fn refusal_toss() -> gui::Animation {
    use gui::motion::{Keyframe, Pose};
    use gui::style::Calc;
    let pose = |x, y, rot, a| {
        Pose::default()
            .translate_x(Some(Calc::px(x)))
            .translate_y(Some(Calc::px(y)))
            .rotate(Some(rot))
            .opacity(Some(a))
    };
    gui::Animation::new(
        vec![
            Keyframe::new(0.0, pose(0.0, -16.0, 0.0, 0.0)),
            Keyframe::new(0.24, pose(0.0, 0.0, -2.0, 1.0)),
            Keyframe::new(0.38, pose(-7.0, 0.0, -4.0, 1.0)),
            Keyframe::new(0.50, pose(7.0, 0.0, 4.0, 1.0)),
            Keyframe::new(0.63, pose(0.0, 0.0, 0.0, 1.0)),
            Keyframe::new(1.0, pose(32.0, -44.0, 22.0, 0.0)),
        ],
        1.25,
        crate::motion::EASE_OUT,
    )
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, PartialEq)]
pub struct DropRefuseProps {
    /// accept setting.
    pub accept: Vec<String>,
    /// max size setting.
    pub max_size: Option<u64>,
    /// on files setting.
    pub on_files: Option<gui::Callback<Vec<ComposerFile>>>,
    /// attached setting.
    pub attached: Vec<ComposerFile>,
    /// drop setting.
    pub drop: Option<FileDrop>,
    /// on pick setting.
    pub on_pick: Option<gui::Callback<FileDrop>>,
}
impl Default for DropRefuseProps {
    fn default() -> Self {
        Self {
            accept: Default::default(),
            max_size: Default::default(),
            on_files: None,
            attached: Default::default(),
            drop: Default::default(),
            on_pick: None,
        }
    }
}
impl DropRefuseProps {
    setters!(accept: Vec<String>, max_size: Option<u64>, attached: Vec<ComposerFile>, drop: Option<FileDrop>);
    /// Install the on files callback.
    #[must_use]
    pub fn on_files(mut self, f: impl Fn(Vec<ComposerFile>) + 'static) -> Self {
        self.on_files = Some(gui::Callback::new(f));
        self
    }
    /// Install the on pick callback.
    #[must_use]
    pub fn on_pick(mut self, f: impl Fn(FileDrop) + 'static) -> Self {
        self.on_pick = Some(gui::Callback::new(f));
        self
    }
}

/// Build the drop refuse.
pub fn drop_refuse<M>(props: impl IntoValue<DropRefuseProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let local = FileDrop::new();
        let route = move || p.with(|x| x.drop).unwrap_or(local);
        let rules = move || p.with(|x| FileRules::accept(&x.accept.join(",")).max_size(x.max_size));
        let last = Signal::new(None::<(u64, Vec<(String, String)>)>);
        let serial = Signal::new(0_u64);
        let timer = crate::generative_ui::parts::Timer::scoped();
        let landing_source = source;
        let landing = move |files, _| {
            let (okay, refused) = rules().sort(files);
            timer.stop();
            if refused.is_empty() {
                last.set(None);
            } else {
                let n = serial.get_untracked().wrapping_add(1);
                serial.set(n);
                last.set(Some((
                    n,
                    refused
                        .into_iter()
                        .map(|r| (r.file.name, rules().refusal(r.reason)))
                        .collect(),
                )));
                timer.start(Duration::from_secs(5), move || last.set(None));
            }
            if !okay.is_empty()
                && let Some(f) = landing_source.now(|x| x.on_files.clone())
            {
                let _ = f.call(okay);
            }
        };
        let field = TextField::new("");
        let attachments = Computed::new(move || {
            p.with(|x| {
                let mut seen = std::collections::HashMap::new();
                x.attached
                    .iter()
                    .map(|f| {
                        let count = seen.entry((f.name.clone(), f.size)).or_insert(0usize);
                        let key = (f.name.clone(), f.size, *count);
                        *count = count.saturating_add(1);
                        key
                    })
                    .collect::<Vec<_>>()
            })
        });
        column()
            .named("drop-refuse")
            .position(Position::Relative)
            .border(1.0)
            .padding(12.0)
            .radius(move || c.get().radius.lg)
            .border_color(move || {
                if route().is_over() {
                    c.get().accent
                } else {
                    c.get().border
                }
            })
            .background(move || c.get().card)
            .child(gui::component::once::component(move || {
                let watch = landing.clone();
                let scope = Signal::new(None::<gui::Scope>);
                let owner = gui::Scope::new();
                let subscribe = move |drop: FileDrop| {
                    if let Some(old) = scope.get_untracked() {
                        old.dispose();
                    }
                    let next = owner.run(gui::Scope::new);
                    let watch = watch.clone();
                    next.run(move || drop.on_land(watch));
                    scope.set(Some(next));
                };
                let first = gui::untrack(route);
                let initial = subscribe.clone();
                gui::component::on_mounted(move || initial(first));
                let _change = gui::watch(route, move |next, _| subscribe(*next));
                div().height(0.0).aria_hidden(true)
            }))
            .child(row().flex_wrap(true).child(each(
                move || attachments.get(),
                Clone::clone,
                move |item| {
                    note(move || {
                        item.with_item(|(name, size, _)| format!("{name} · {}", crate::content::format_size(*size)))
                    })
                    .padding(5.0)
                    .background(move || c.get().inset)
                    .radius(move || c.get().radius.sm)
                },
            )))
            .child(
                text_input(&field)
                    .aria_label("Message")
                    .placeholder("Ask anything".to_owned())
                    .padding(6.0),
            )
            .child(row().child(note(move || rules().hint()).flex_grow(1.0)).child(show(
                move || p.with(|x| x.on_pick.is_some()),
                move || {
                    button(
                        "drop-refuse-pick",
                        || "Choose files".into(),
                        move || {
                            if let Some(f) = source.now(|x| x.on_pick.clone()) {
                                let _ = f.call(route());
                            }
                        },
                    )
                },
            )))
            .child(
                note(move || {
                    last.with(|value| {
                        value.as_ref().map_or_else(String::new, |(_, rows)| {
                            rows.iter()
                                .map(|(name, reason)| format!("{name}: {reason}"))
                                .collect::<Vec<_>>()
                                .join("; ")
                        })
                    })
                })
                .named("drop-refuse-reason")
                .role(Role::Status)
                .aria_live(gui::Live::Polite),
            )
            .child(each(
                move || {
                    last.with(|v| {
                        v.as_ref()
                            .and_then(|(n, r)| r.first().map(|(s, _)| (*n, s.clone())))
                            .filter(|_| pointer_motion())
                            .into_iter()
                            .collect::<Vec<_>>()
                    })
                },
                |v| v.0,
                move |item| {
                    div()
                        .position(Position::Absolute)
                        .top(0.0)
                        .right(10.0)
                        .padding(9.0)
                        .aria_hidden(true)
                        .inert(true)
                        .background(move || c.get().status.red.bg)
                        .radius(move || c.get().radius.md)
                        .child(note(move || item.with_item(|x| x.1.clone())))
                        .opacity(0.0)
                        .animation(move || pointer_motion().then(|| refusal_toss()))
                },
            ))
            .into_element()
    })
    .into_element()
}
