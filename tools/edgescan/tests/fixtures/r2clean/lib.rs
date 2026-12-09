//! Review round 1 false positives and accepted shapes: nothing here may be flagged.

fn helper(f: impl Fn() -> u32) -> u32 {
    f()
}

fn takes<G: Fn() -> u32>(g: G) -> u32 {
    g()
}

fn plain_fn() -> u32 {
    1
}

// Item 1: code that exists only under test is skipped.
#[cfg(test)]
pub fn cfg_test<F: Fn() -> u32>(f: F) -> u32 {
    helper(|| f())
}

#[cfg(all(test, feature = "testing"))]
pub fn cfg_all_test<F: Fn() -> u32>(f: F) -> u32 {
    helper(|| f())
}

// Item 4: a later `let` of the same name that is not a closure shadows the closure.
pub fn shadowed<F: Fn() -> u32>(f: F) -> u32 {
    let cb = || 1;
    let one = cb();
    let cb = plain_fn;
    takes(cb) + f() + one
}

// Item 4: a closure bound in an inner block does not leak out of it.
pub fn scoped<F: Fn() -> u32>(f: F) -> u32 {
    let n = {
        let cb = || 2;
        cb()
    };
    let cb = plain_fn;
    takes(cb) + f() + n
}

// Item 5: std iterator, Option and Result adapters are not engine-chain handoffs.
pub fn adapters<F: Fn(u32) -> u32>(f: F, xs: &[u32]) -> u32 {
    let a: u32 = xs.iter().map(|x| x + 1).filter(|x| *x > 1).sum();
    xs.iter().for_each(|x| {
        let _ = x;
    });
    let b = xs.first().map_or(0, |x| *x);
    a + b + f(0)
}

// Item 3: a tuple-struct constructor stores the closure (legitimate erasure). (Round 3: a `&mut || ..` thunk to a
// `dyn` callee is flagged now and takes a keep row; it lives in `r3miss/`.)
pub struct Wrapper<G>(G);

pub fn tuple_struct<F: Fn() -> u32>(f: F) -> Wrapper<impl Fn() -> u32> {
    Wrapper(move || f())
}
