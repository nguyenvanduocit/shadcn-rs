//! Chip reorder interaction.

use super::run_check::{icon_mark, pointer_motion, row};
use gui::component::each;
use gui::component::once;
use gui::prelude::*;
use gui::style::Calc;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{DragPhase, Icon, Key, NamedKey, Role, Signal, text_bound};
use std::collections::BTreeMap;
use std::time::Duration;

/// Mark shown on a context chip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChipReorderKind {
    /// Document.
    #[default]
    File,
    /// URL.
    Link,
    /// Picture.
    Image,
    /// Note.
    Note,
}
/// One reorderable context item.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChipReorderItem {
    /// Stable identifier.
    pub id: String,
    /// Visible name.
    pub label: String,
    /// Source type.
    pub kind: ChipReorderKind,
}
impl ChipReorderItem {
    /// Construct a file chip with its stable key.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            ..Self::default()
        }
    }
    setters!(kind:ChipReorderKind);
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct ChipReorderProps {
    /// chips setting.
    pub chips: Vec<ChipReorderItem>,
    /// on reorder setting.
    pub on_reorder: Option<gui::Callback<Vec<String>>>,
    /// label setting.
    pub label: String,
}
impl Default for ChipReorderProps {
    fn default() -> Self {
        Self {
            chips: Default::default(),
            on_reorder: None,
            label: "Context".into(),
        }
    }
}
impl ChipReorderProps {
    setters!(chips: Vec<ChipReorderItem>, label: String);
    /// Install the on reorder callback.
    #[must_use]
    pub fn on_reorder(mut self, f: impl Fn(Vec<String>) + 'static) -> Self {
        self.on_reorder = Some(gui::Callback::new(f));
        self
    }
}

/// Build the chip reorder.
pub fn chip_reorder<M>(props: impl IntoValue<ChipReorderProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let keys = Computed::new(move || p.with(|p| p.chips.iter().map(|item| item.id.clone()).collect::<Vec<_>>()));
        let held = Signal::new(None::<String>);
        let order = Signal::new(Vec::<String>::new());
        let drag = Signal::new(None::<(f32, f32, usize)>);
        let pointer_delta = Signal::new(0.0_f32);
        let moved = Signal::new(false);
        let said = Signal::new(None::<String>);
        let records = Computed::new(move || {
            p.with(|p| {
                p.chips
                    .iter()
                    .map(|item| (item.id.clone(), item.clone()))
                    .collect::<BTreeMap<_, _>>()
            })
        });
        let visible = move || if held.get().is_some() { order.get() } else { keys.get() };
        let cancel = move || {
            held.set(None);
            drag.set(None);
            pointer_delta.set(0.0);
            moved.set(false);
        };
        let _reset = gui::watch(move || keys.get(), move |_, _| cancel());
        let grab = move |id: String| {
            order.set(keys.get_untracked());
            held.set(Some(id));
        };
        let place = move |id: &str, target: usize| {
            let mut next = order.get_untracked();
            let Some(index) = next.iter().position(|k| k == id) else {
                return;
            };
            let target = target.min(next.len().saturating_sub(1));
            if target == index {
                return;
            }
            let key = next.remove(index);
            next.insert(target, key);
            order.set(next);
            said.set(Some(format!("Position {} of {}", target + 1, keys.with(Vec::len))));
        };
        let drop = move || {
            let next = order.get_untracked();
            cancel();
            if next != keys.get_untracked()
                && let Some(f) = source.now(|p| p.on_reorder.clone())
            {
                let _ = f.call(next);
            }
        };
        row()
            .named("chip-reorder")
            .role(Role::List)
            .aria_label(move || p.with(|p| p.label.clone()))
            .overflow_x(Overflow::Scroll)
            .child(each(visible, String::clone, move |item| {
                let id = Signal::new(item.key());
                let current = move || item.index();
                let data = move || records.with(|items| items.get(&id.get()).cloned().unwrap_or_default());
                let active = move || held.get().as_ref() == Some(&id.get());
                let offset = Signal::new(None::<(Duration, f32)>);
                let tick = crate::agents::parts::use_now(Duration::from_millis(16), move || offset.get().is_some());
                let timer = crate::generative_ui::parts::Timer::scoped();
                let shift = move || {
                    offset.get().map_or(0.0, |(at, amount)| {
                        let elapsed = tick.get().saturating_sub(at).as_secs_f32();
                        amount * (1.0 - crate::motion::EASE_OUT.at((elapsed / 0.30).min(1.0)))
                    })
                };
                let _move = gui::watch(current, move |next, previous| {
                    timer.stop();
                    if pointer_motion() && !(active() && moved.get_untracked()) {
                        let old = crate::generative_ui::parts::fcount(*previous);
                        let new = crate::generative_ui::parts::fcount(*next);
                        let from = (old - new) * 132.0 + shift();
                        offset.set(Some((gui::clock::current_time(), from)));
                        timer.start(Duration::from_millis(300), move || offset.set(None));
                    } else {
                        offset.set(None);
                    }
                });
                shadcn::button(shadcn::ButtonVariant::Outline, shadcn::ButtonSize::Sm)
                    .named("chip-reorder-chip")
                    .width(124.0)
                    .aria_label(move || {
                        format!(
                            "{}, position {} of {}",
                            data().label,
                            current() + 1,
                            keys.with(Vec::len)
                        )
                    })
                    .aria_pressed(move || super::run_check::toggled(active()))
                    .background(move || if active() { c.get().fill_active } else { c.get().card })
                    .scale(move || if active() && pointer_motion() { 1.035 } else { 1.0 })
                    .translate_x(move || {
                        if crate::motion::reduced() {
                            Calc::px(0.0)
                        } else if active() && moved.get() {
                            let original = drag.get().map_or(current(), |(_, _, i)| i);
                            let from = crate::generative_ui::parts::fcount(original);
                            let to = crate::generative_ui::parts::fcount(current());
                            Calc::px(pointer_delta.get() - (to - from) * 132.0)
                        } else {
                            Calc::px(shift())
                        }
                    })
                    .child(
                        row()
                            .child(gui::component::dynamic_view(
                                move || data().kind,
                                move |kind| {
                                    let glyph = match kind {
                                        ChipReorderKind::File => Icon::File,
                                        ChipReorderKind::Link => Icon::Link2,
                                        ChipReorderKind::Image => Icon::Image,
                                        ChipReorderKind::Note => Icon::FileText,
                                    };
                                    icon_mark(glyph, 14.0).text_color(move || c.get().accent)
                                },
                            ))
                            .child(text_bound(move || data().label).truncate(true)),
                    )
                    .on_click(move |_| {
                        if active() {
                            drop();
                        } else {
                            grab(id.get_untracked());
                        }
                    })
                    .into_div()
                    .on_key_down(move |e| {
                        if !active() {
                            return false;
                        }
                        match e.key {
                            Key::Named(NamedKey::Escape) => cancel(),
                            Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowUp) => {
                                place(&id.get_untracked(), current().saturating_sub(1))
                            }
                            Key::Named(NamedKey::ArrowRight | NamedKey::ArrowDown) => {
                                place(&id.get_untracked(), current().saturating_add(1))
                            }
                            _ => return false,
                        }
                        true
                    })
                    .on_drag(move |e| match e.phase {
                        DragPhase::Start => {
                            drag.set(Some((e.x, e.bounds.width + 8.0, current())));
                            moved.set(false);
                        }
                        DragPhase::Move => {
                            let Some((x, width, index)) = drag.get_untracked() else {
                                return;
                            };
                            let dx = e.x - x;
                            if !moved.get_untracked() {
                                if dx.abs() < primitives::carousel::CLICK_SLOP {
                                    return;
                                }
                                gui::interact::claim_press();
                                moved.set(true);
                                grab(id.get_untracked());
                            }
                            pointer_delta.set(dx);
                            let steps = crate::generative_ui::parts::whole(f64::from(dx / width.max(1.0)).round());
                            let target = i64::try_from(index).unwrap_or(i64::MAX).saturating_add(steps).max(0);
                            let target = usize::try_from(target).unwrap_or(usize::MAX);
                            place(&id.get_untracked(), target);
                        }
                        DragPhase::End => {
                            if moved.get_untracked() {
                                drop();
                            } else {
                                drag.set(None);
                            }
                        }
                        DragPhase::Cancel => {
                            if moved.get_untracked() {
                                cancel();
                            } else {
                                drag.set(None);
                            }
                        }
                    })
            }))
            .child(crate::agents::parts::announcer("chip-reorder-moved", move || {
                said.get()
            }))
            .into_element()
    })
    .into_element()
}
