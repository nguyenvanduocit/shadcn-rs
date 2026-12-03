//! Rows that hold their place while a long text streams: a list of values (lines, blocks, cells) where row `i`
//! keeps one signal for its whole life. A new token changes the last row's signal alone, so only that row's
//! bindings run; finished rows are never rebuilt, and a row is mounted once, when the list first grows to it.
//! Rows past a shrink are disposed with their signals, so nothing grows without bound.

use gui::component::{Each, each};
use gui::{Effect, Scope, Signal};

/// The row signals and the effect that feeds them; built in a component's setup, owned by it.
pub(crate) struct Rows<T: 'static> {
    rows: Signal<Vec<(usize, Signal<T>)>>,
}

impl<T: 'static> Clone for Rows<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: 'static> Copy for Rows<T> {}

impl<T: Clone + PartialEq + 'static> Rows<T> {
    /// Rows fed by `source` (tracked): row `i` is set only when its value differs.
    pub(crate) fn new(source: impl Fn() -> Vec<T> + 'static) -> Self {
        let owner = Scope::new();
        let rows: Signal<Vec<(usize, Signal<T>)>> = Signal::new(Vec::new());
        let _feed = Effect::new(move || {
            let next = source();
            owner.run(|| update(rows, next));
        });
        Self { rows }
    }

    /// How many rows there are (tracked).
    pub(crate) fn len(self) -> usize {
        self.rows.with(Vec::len)
    }

    /// Row `i`'s signal, untracked: what a row's view reads its value from.
    pub(crate) fn signal(self, i: usize) -> Option<Signal<T>> {
        self.rows.with_untracked(|r| r.get(i).map(|(_, s)| *s))
    }

    /// Each row built once by `build(index, value)`, keyed by its index.
    pub(crate) fn view<E: gui::IntoElement>(self, build: impl Fn(usize, Signal<T>) -> E + 'static) -> Each {
        let rows = self.rows;
        each(
            move || rows.get(),
            |(i, _)| *i,
            move |row| {
                let (i, value) = row.item_untracked();
                build(i, value)
            },
        )
    }
}

fn update<T: Clone + PartialEq + 'static>(rows: Signal<Vec<(usize, Signal<T>)>>, next: Vec<T>) {
    let current = rows.get_untracked();
    for ((_, s), v) in current.iter().zip(next.iter()) {
        if s.with_untracked(|old| old != v) {
            s.set(v.clone());
        }
    }
    if current.len() == next.len() {
        return;
    }
    let mut kept: Vec<(usize, Signal<T>)> = current.iter().take(next.len()).copied().collect();
    for (_, gone) in current.iter().skip(next.len()) {
        gone.dispose();
    }
    let start = kept.len();
    kept.extend(
        next.into_iter()
            .enumerate()
            .skip(start)
            .map(|(i, v)| (i, Signal::new(v))),
    );
    rows.set(kept);
}
