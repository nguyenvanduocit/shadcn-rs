//! The run-once API (ADR-0026, ADR-0037): a body that runs once per mount
//! and a model whose form is fixed at the call.
//!
//! Before K8, run-once and old descriptions share the one expander
//! (ADR-0037, A6): [`component`] is an instance whose setup runs the body
//! once and whose render gives back what it built, so nothing of the body
//! runs again. Values change through bindings, structure through `show`,
//! `each` and `dynamic_view`. Keep a theme, design, or model handle in the
//! body and read its changing properties in an attribute binding or a
//! structure control. A value read in the body is a mount-time snapshot.
//! K8 re-exports this module at the root and
//! deletes the old forms.

use std::fmt;

use super::{Bind, Callback, ComponentElement, Model, Source};
use crate::element::IntoElement;
use crate::reactive::Signal;

/// A run-once instance: `body` runs once, in the instance's own scope (what
/// it makes, provides and registers is the instance's, ended as it
/// unmounts), and builds the description it shows for its life.
///
/// A run-once description inside an old render is built in that
/// component's setup, never by the render (ADR-0026, "Migration").
#[must_use]
pub fn component<E, F>(body: F) -> ComponentElement
where
    E: IntoElement,
    F: FnOnce() -> E + Clone + 'static,
{
    let mut c = super::component((), move |_| {
        let built = body().into_element();
        move || built.clone()
    });
    c.name = super::short_name::<F>();
    c
}

/// A bind as a run-once body reads and writes it (Vue's `useModel`): its
/// form is fixed by the [`Bind`] it was made from, for the instance's life.
/// `Copy`.
///
/// - bound to a [`Model`]: reads the model, writes it (its own `on_change`
///   too), then the bind's `on_change`;
/// - shown as a value: reads that value, and a write only calls
///   `on_change`: a caller that refuses keeps what is shown;
/// - kept from a default: reads and writes its own value.
pub struct UseModel<T: 'static> {
    shown: Signal<T>,
    write: Signal<Writes<T>>,
    caller: bool,
}

/// What a write goes to beside the shown value.
#[derive(Clone)]
struct Writes<T: 'static> {
    model: Option<Model<T>>,
    on_change: Option<Callback<T>>,
    /// The value is the caller's plain value: a write only tells.
    told_only: bool,
}

impl<T: 'static> Clone for UseModel<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: 'static> Copy for UseModel<T> {}

impl<T: 'static> PartialEq for UseModel<T> {
    fn eq(&self, other: &Self) -> bool {
        self.shown == other.shown
    }
}

impl<T: 'static> fmt::Debug for UseModel<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("once::UseModel")
    }
}

/// The model of `bind`, its form fixed here (called in a body).
#[must_use]
#[track_caller]
pub fn use_model<T: Clone + PartialEq + 'static>(bind: Bind<T>) -> UseModel<T> {
    let Bind { source, on_change } = bind;
    let (shown, model, told_only, caller) = match source {
        Source::Model(m) => (m.signal(), Some(m), false, true),
        Source::Value(v) => (Signal::new(v), None, true, true),
        Source::Default(v) => (Signal::new(v), None, false, false),
    };
    UseModel {
        shown,
        write: Signal::new(Writes {
            model,
            on_change,
            told_only,
        }),
        caller,
    }
}

impl<T: Clone + PartialEq + 'static> UseModel<T> {
    fn is_alive(&self) -> bool {
        self.write.is_alive() && self.shown.is_alive()
    }

    /// The value, tracked, or none after the binding or source was disposed.
    #[must_use]
    pub fn get(&self) -> Option<T> {
        self.with(Clone::clone)
    }

    /// The value, untracked, or none after disposal.
    #[must_use]
    pub fn get_untracked(&self) -> Option<T> {
        self.is_alive().then(|| self.shown.get_untracked())
    }

    /// Borrow the live value, tracked, or skip the call after disposal.
    pub fn with<R>(&self, f: impl FnOnce(&T) -> R) -> Option<R> {
        self.is_alive().then(|| self.shown.with(f))
    }

    /// Whether the caller keeps the value (a model or a plain value).
    #[must_use]
    pub fn is_controlled(&self) -> bool {
        self.caller
    }

    /// Write `value`: nothing when it equals the shown one (`T`'s
    /// `PartialEq`, ADR-0025). The value is written before `on_change` is
    /// called (ADR-0026), so a callback that panics leaves the model
    /// written. A bind shown as a value is only told.
    pub fn set(&self, value: T) {
        if !self.is_alive() || self.shown.with_untracked(|v| *v == value) {
            return;
        }
        let (model, on_change, told_only) = self
            .write
            .with_untracked(|w| (w.model.clone(), w.on_change.clone(), w.told_only));
        match model {
            Some(m) => m.set(value.clone()),
            None if !told_only => self.shown.set(value.clone()),
            None => {}
        }
        if self.write.is_alive()
            && let Some(f) = on_change
        {
            f.call(value);
        }
    }

    /// Change the value in place.
    pub fn update(&self, f: impl FnOnce(&mut T)) {
        let Some(mut v) = self.get_untracked() else { return };
        f(&mut v);
        self.set(v);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use super::{component, use_model};
    use crate::app::Scenario;
    use crate::component::show;
    use crate::element::IntoElement;
    use crate::reactive::Signal;
    use crate::style::{Display, Position};
    use crate::styled::Styled;
    use crate::{Bind, Element, div};

    fn scenario(f: impl Fn() -> Element + 'static) -> Scenario {
        let mut s = Scenario::measuring(f, 400, 200, 1.0).expect("a scenario");
        s.check_cold(true);
        s.settle().expect("settled");
        s
    }

    fn x_of(s: &Scenario, name: &str) -> Option<f32> {
        s.last()
            .nodes
            .iter()
            .find(|n| n.name == Some(name))
            .map(|n| n.bounds(crate::inspect::OUTSIDE).x)
    }

    /// The body runs once: the parent drawing again runs nothing of it.
    #[test]
    fn a_body_runs_once() {
        let runs = Rc::new(Cell::new(0_u32));
        let tick = Signal::new(0_u32);
        let r = Rc::clone(&runs);
        let mut s = scenario(move || {
            tick.get();
            let r = Rc::clone(&r);
            div()
                .child(component(move || {
                    r.set(r.get() + 1);
                    div().width(10.0).height(10.0)
                }))
                .into_element()
        });
        s.act("parent again", || tick.set(1));
        s.settle().expect("settled");
        assert_eq!(runs.get(), 1);
    }

    /// The three forms of a bind, fixed at the call: a refused write to a
    /// value leaves it shown; a default keeps its own; a model is written.
    #[test]
    fn use_model_keeps_the_form_of_its_bind() {
        let owner = crate::reactive::Scope::new();
        owner.run(|| {
            let told = Rc::new(Cell::new(0_u32));
            let t = Rc::clone(&told);
            let value = use_model(Bind::value(1_u32).on_change(move |_| t.set(t.get() + 1)));
            value.set(2);
            assert_eq!(value.get_untracked(), Some(1), "a value is only told");
            assert_eq!(told.get(), 1);
            let own = use_model(Bind::default_value(1_u32));
            own.set(3);
            assert_eq!(own.get_untracked(), Some(3));
            assert!(!own.is_controlled());
            let m = Signal::new(1_u32);
            let bound = use_model(Bind::model(m));
            bound.set(4);
            assert_eq!(m.get_untracked(), 4);
            m.set(5);
            assert_eq!(bound.get_untracked(), Some(5), "it reads the caller's model");
        });
        owner.dispose();
    }

    #[test]
    fn a_late_model_write_after_unmount_is_dropped() {
        let owner = crate::reactive::Scope::new();
        owner.run(|| {
            let value = Signal::new(1_u32);
            let part = crate::reactive::Scope::new();
            let answer = part.run(|| use_model(Bind::model(value)));
            part.dispose();
            answer.set(2);
            assert_eq!(answer.get(), None);
            answer.update(|_| panic!("an expired update ran"));
            assert_eq!(value.get_untracked(), 1);
        });
        owner.dispose();
    }

    /// Exercise both lifetime orders: a callback can expire while the binding is
    /// still mounted (for example, in a sleeping list), or the binding can expire first.
    #[test]
    fn writes_respect_the_binding_and_callback_owners_independently() {
        for seed in 0_u32..32 {
            let owner = crate::reactive::Scope::new();
            owner.run(|| {
                let value = Signal::new(0_u32);
                let calls = Signal::new(0_u32);
                let callback_owner = crate::reactive::Scope::new();
                let callback = callback_owner.run(|| crate::Callback::new(move |v| calls.set(v)));
                let part = crate::reactive::Scope::new();
                let answer = part.run(|| use_model(Bind::model(value).on_change(callback)));
                let (part_end, callback_end) = (seed % 4, (seed / 4) % 4);
                let (mut part, mut callback_owner) = (Some(part), Some(callback_owner));
                let mut last_call = 0;
                let mut last_value = 0;
                for step in 0..5 {
                    if step == callback_end
                        && let Some(scope) = callback_owner.take()
                    {
                        scope.dispose();
                    }
                    if step == part_end
                        && let Some(scope) = part.take()
                    {
                        scope.dispose();
                    }
                    if seed < 16 {
                        answer.set(step + 1);
                    } else {
                        answer.update(|v| *v = step + 1);
                    }
                    if step < part_end {
                        last_value = step + 1;
                        if step < callback_end {
                            last_call = last_value;
                        }
                    }
                    assert_eq!(value.get_untracked(), last_value, "seed {seed}, step {step}");
                    assert_eq!(calls.get_untracked(), last_call, "seed {seed}, step {step}");
                    assert_eq!(answer.get(), (step < part_end).then_some(last_value));
                }
            });
            owner.dispose();
        }
    }

    /// A `show` inside a body's box places its absolute row against the
    /// positioned box, as one placed directly does. (At the root of a body
    /// a control node still gets the old expander's implicit box until K8:
    /// docs/issues.tsv, owner K8.)
    #[test]
    fn a_show_inside_a_body_places_its_absolute_row() {
        let s = scenario(|| {
            component(|| {
                div()
                    .display(Display::Flex)
                    .position(Position::Relative)
                    .child(div().width(100.0).height(10.0))
                    .child(show(
                        || true,
                        || {
                            div()
                                .named("bar")
                                .position(Position::Absolute)
                                .left(50.0)
                                .width(10.0)
                                .height(10.0)
                        },
                    ))
            })
            .into_element()
        });
        assert_eq!(x_of(&s, "bar"), Some(50.0));
    }
}
