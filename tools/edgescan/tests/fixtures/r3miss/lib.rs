//! Review round 2 shapes still missed: every fn named here must be flagged, each with its own key.

fn helper(f: impl Fn() -> u32) -> u32 {
    f()
}

fn with_ref(f: &impl Fn() -> u32) -> u32 {
    f()
}

fn with_mut(f: &mut impl FnMut() -> u32) -> u32 {
    f()
}

fn erased(f: &mut dyn FnMut()) {
    f()
}

// Item 1: a closure literal borrowed in place and handed to a call.
pub fn borrowed_literal<F: Fn() -> u32>(f: F) -> u32 {
    with_ref(&|| f())
}

pub fn borrowed_mut_literal<F: Fn() -> u32>(f: F) -> u32 {
    with_mut(&mut || f())
}

// Item 1: the same shape to a `&mut dyn FnMut` callee is flagged too (the scan cannot tell); it takes a keep row.
pub fn dyn_thunk<F: FnOnce() -> u32>(f: F) -> u32 {
    let mut f = Some(f);
    let mut out = 0;
    erased(&mut || {
        if let Some(f) = f.take() {
            out = f();
        }
    });
    out
}

// Item 2: two distinct traits named `Read` in sibling modules, each implemented for the same type.
pub struct Holder<F>(F);

mod a {
    pub trait Read {
        fn read(&self) -> u32;
    }

    impl<F: Fn() -> u32> Read for super::Holder<F> {
        fn read(&self) -> u32 {
            super::helper(|| (self.0)())
        }
    }
}

mod b {
    pub trait Read {
        fn read(&self) -> u32;
    }

    impl<F: Fn() -> u32> Read for super::Holder<F> {
        fn read(&self) -> u32 {
            super::helper(|| (self.0)() + 1)
        }
    }
}
