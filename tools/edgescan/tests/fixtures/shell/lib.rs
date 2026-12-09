//! The accepted shapes (handoff-gui-mono forms G, D, P): the scan passes this crate with an empty allowlist.

use std::rc::Rc;

pub struct Node {
    handlers: Vec<Rc<dyn Fn(u32)>>,
}

impl Node {
    /// Boxes at the edge and hands the box to a non-generic inner fn.
    pub fn on_click(self, f: impl Fn(u32) + 'static) -> Self {
        self.on_click_rc(Rc::new(f))
    }

    fn on_click_rc(mut self, f: Rc<dyn Fn(u32)>) -> Self {
        self.handlers.push(f);
        self
    }
}

/// A shell that forwards the caller's closure by value to its inner fn. (An out-slot thunk, `&mut |v| ..` to a
/// `&mut dyn FnMut`, is flagged since round 3 and takes a keep row: see `r3miss/`.)
pub fn with<R>(f: impl FnOnce(&mut u32) -> R) -> R {
    with_inner(f)
}

fn with_inner<R, G: FnOnce(&mut u32) -> R>(f: G) -> R {
    let mut v = 0;
    f(&mut v)
}

/// A non-generic fn may be as long as it likes and build any closures.
pub fn plain(xs: &[u32]) -> u32 {
    let a = xs.iter().map(|x| x + 1).sum::<u32>();
    let b = xs.iter().filter(|x| **x > 2).count() as u32;
    let c = a * 2;
    let d = b * 3;
    let e = c + d;
    let g = e - 1;
    let h = g + 1;
    let i = h * 2;
    let j = i / 2;
    j + a + b + c + d + e + g + h + i
}

#[cfg(test)]
mod tests {
    /// Test code is not scanned.
    pub fn fat<F: Fn() -> u32>(f: F) -> u32 {
        let v: Vec<u32> = (0..10).map(|i| i + f()).collect();
        v.iter().map(|x| x * 2).sum()
    }
}
