//! A child module, reached through `mod engine;`, so the fixture also checks the module walk.

pub fn with<R>(f: impl FnOnce(&u32) -> R) -> R {
    f(&0)
}

pub fn with_build(f: impl FnOnce() -> u32) -> u32 {
    f()
}
