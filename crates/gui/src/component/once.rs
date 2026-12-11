//! The run-once API (ADR-0026, ADR-0037): a body that runs once per mount
//! and a model whose form is fixed at the call.
//!
//! Changing values are read in bindings, and controls own changing structure.

use std::fmt;

use super::{Bind, Callback, ComponentElement, Model, Source};
use crate::element::IntoElement;
use crate::reactive::Signal;

/// A run-once instance: `body` runs once, in the instance's own scope (what
/// it makes, provides and registers is the instance's, ended as it
/// unmounts), and builds the description it shows for its life.
///
/// Field data names it by the static code of this call: its body's type,
/// the call site of this constructor and its label (ADR-0051 §3.1, D395),
/// so `#[track_caller]` holds in every build. A body chosen at run time is
/// one site per type, call site and label, as the rows of a list are: fn
/// pointers or boxed bodies picked from a table at one call site, a closure
/// that calls a captured fn pointer or `&dyn Fn`, and identical fns the
/// optimiser folds into one. Give each such body its own
/// [`ComponentElement::named`] (a router names its routes) to tell them
/// apart in field data.
#[must_use]
#[track_caller]
pub fn component<E, F>(body: F) -> ComponentElement
where
    E: IntoElement,
    F: FnOnce() -> E + Clone + 'static,
{
    crate::engine::stored_kind(crate::engine::Site::Render);
    ComponentElement {
        retry_window: false,
        key: None,
        name: super::short_name::<F>(),
        site: crate::profile::site::Key::Body(crate::profile::site::Body {
            type_id: std::any::TypeId::of::<F>(),
            at: std::panic::Location::caller(),
            ty: std::any::type_name::<F>(),
            label: None,
        }),
        mount: super::Mount::Body(Box::new(move || body.clone()().into_element())),
        type_id: std::any::TypeId::of::<F>(),
        fallthrough: None,
        slot: None,
    }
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
    shown: Shown<T>,
    write: Signal<Writes<T>>,
    caller: bool,
}

enum Shown<T: 'static> {
    Signal(Signal<T>),
    Getter(Signal<super::BindGetter<T>>),
}

impl<T> Clone for Shown<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Shown<T> {}

/// What a write goes to beside the shown value.
#[derive(Clone)]
struct Writes<T: 'static> {
    model: Option<Model<T>>,
    on_change: Option<Callback<T>>,
}

impl<T: 'static> Clone for UseModel<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: 'static> Copy for UseModel<T> {}

impl<T: 'static> PartialEq for UseModel<T> {
    fn eq(&self, other: &Self) -> bool {
        match (self.shown, other.shown) {
            (Shown::Signal(a), Shown::Signal(b)) => a == b,
            (Shown::Getter(a), Shown::Getter(b)) => a == b,
            _ => false,
        }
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
    let (shown, model, caller) = match source {
        Source::Model(m) => (Shown::Signal(m.signal()), Some(m), true),
        Source::Value(v) => (Shown::Signal(Signal::new(v)), None, true),
        Source::Getter(f) => (Shown::Getter(Signal::new(f)), None, true),
        Source::Default(v) => (Shown::Signal(Signal::new(v)), None, false),
    };
    UseModel {
        shown,
        write: Signal::new(Writes { model, on_change }),
        caller,
    }
}

impl<T: Clone + PartialEq + 'static> UseModel<T> {
    fn is_alive(&self) -> bool {
        self.write.is_alive()
            && match self.shown {
                Shown::Signal(s) => s.is_alive(),
                Shown::Getter(s) => s.is_alive(),
            }
    }

    /// The value, tracked, or none after the binding or source was disposed.
    #[must_use]
    #[cfg_attr(debug_assertions, track_caller)]
    pub fn get(&self) -> Option<T> {
        self.with(Clone::clone)
    }

    /// The value, untracked, or none after disposal.
    #[must_use]
    pub fn get_untracked(&self) -> Option<T> {
        crate::reactive::untracked(|| self.get())
    }

    /// Borrow the live value, tracked, or skip the call after disposal.
    #[cfg_attr(debug_assertions, track_caller)]
    pub fn with<R>(&self, f: impl FnOnce(&T) -> R) -> Option<R> {
        if !self.is_alive() {
            return None;
        }
        match self.shown {
            Shown::Signal(s) => Some(s.with(f)),
            Shown::Getter(s) => {
                // Release the arena borrow before calling a getter that can unmount us.
                let getter = s.get_untracked();
                let value = getter.read();
                self.is_alive().then(|| f(&value))
            }
        }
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
        if crate::reactive::untracked(|| self.with(|v| *v == value)) != Some(false) || !self.is_alive() {
            return;
        }
        let Writes { model, on_change } = self.write.get_untracked();
        if let Some(m) = model {
            m.set(value.clone());
        } else if !self.caller
            && let Shown::Signal(s) = self.shown
        {
            s.set(value.clone());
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

    fn scenario(f: impl Fn() -> Element + Clone + 'static) -> Scenario {
        let mut s = Scenario::measuring(f, 400, 200, 1.0).expect("a scenario");
        s.check_cold(true);
        s.settle().expect("settled");
        s
    }

    fn x_of(s: &Scenario, name: &str) -> Option<f32> {
        s.last()
            .walk()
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
            let r = Rc::clone(&r);
            div()
                .width(move || if tick.get() == 0 { 50.0 } else { 60.0 })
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

    #[test]
    fn two_updates_in_one_turn_read_the_latest_caller_value() {
        let caller = Signal::new(10_i32);
        let scope = crate::reactive::Scope::new();
        let model = scope.run(|| use_model(Bind::<i32>::value(move || caller.get()).on_change(move |v| caller.set(v))));
        let mut s = scenario(|| div().into_element());
        s.act("increment twice", || {
            model.update(|v| *v += 1);
            model.update(|v| *v += 1);
        });
        assert_eq!(caller.get(), 12);
        scope.dispose();
    }

    #[test]
    fn equal_write_rejects_a_getter_that_writes_live_state() {
        let scope = crate::reactive::Scope::new();
        scope.run(|| {
            let elsewhere = Signal::new(0);
            let impure = Signal::new(true);
            let model = use_model(Bind::<i32>::value(move || {
                let local = Signal::new(0);
                local.set(4);
                if impure.get() {
                    elsewhere.set(9);
                }
                local.get()
            }));
            let fault = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| model.set(4)));
            assert_eq!(elsewhere.get(), 0, "equal write changed live state");
            let fault = fault.expect_err("getter write must fault");
            assert!(
                fault
                    .downcast_ref::<String>()
                    .is_some_and(|s| s.contains("Bind::value getter"))
            );
            impure.set(false);
            assert_eq!(model.get(), Some(4));
        });
        scope.dispose();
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
