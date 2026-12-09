//! Review round 1 shapes the scan missed: every fn named here must be flagged.

fn helper(f: impl Fn() -> u32) -> u32 {
    f()
}

// Item 1: production code under a cfg that mentions `test` but does not require it.
#[cfg(not(any(test, feature = "testing")))]
pub fn cfg_not_any<F: Fn() -> u32>(f: F) -> u32 {
    helper(|| f())
}

#[cfg(any(test, debug_assertions))]
pub fn cfg_any_debug<F: Fn() -> u32>(f: F) -> u32 {
    helper(|| f())
}

// Item 2: a method-level where clause bounding the impl's type parameter.
pub struct Holder<F>(F);

impl<F> Holder<F> {
    pub fn run(&self) -> u32
    where
        F: Fn() -> u32,
    {
        helper(|| (self.0)())
    }
}

// Item 3: closures by reference, wrapped in `Some`, in a tuple, and a generic fn nested in a body.
fn generic_ref<G: Fn() -> u32>(g: &G) -> u32 {
    g()
}

fn generic_mut<G: FnMut() -> u32>(g: &mut G) -> u32 {
    g()
}

fn maybe<G: Fn() -> u32>(g: Option<G>) -> u32 {
    if let Some(g) = g { g() } else { 0 }
}

fn pair<G: Fn() -> u32>(p: (u32, G)) -> u32 {
    p.0 + (p.1)()
}

pub fn by_ref<F: Fn() -> u32>(f: F) -> u32 {
    generic_ref(&f)
}

pub fn by_ref_mut<F: FnMut() -> u32>(mut f: F) -> u32 {
    generic_mut(&mut f)
}

pub fn by_ref_let<F: Fn() -> u32>(f: F) -> u32 {
    let g = move || f() + 1;
    generic_ref(&g)
}

pub fn wrapped_some<F: Fn() -> u32>(f: F) -> u32 {
    maybe(Some(move || f()))
}

pub fn in_tuple<F: Fn() -> u32>(f: F) -> u32 {
    pair((1, move || f()))
}

pub fn outer() -> u32 {
    fn inner<F: Fn() -> u32>(f: F) -> u32 {
        helper(move || f())
    }
    inner(|| 1)
}

// Item 6: two impls with the same method name on the same type must get different keys.
pub trait Run {
    fn go(&self) -> u32;
}

pub trait Walk {
    fn go(&self) -> u32;
}

pub struct Wrap<F>(F);

impl<F: Fn() -> u32> Run for Wrap<F> {
    fn go(&self) -> u32 {
        helper(|| (self.0)())
    }
}

impl<F: Fn() -> u32> Walk for Wrap<F> {
    fn go(&self) -> u32 {
        helper(|| (self.0)() + 1)
    }
}
