fn helper(f: impl Fn() -> u32) -> u32 {
    f()
}

/// Flagged: proves the `cfg_attr` branch was scanned.
pub fn fat_on_unix<F: Fn() -> u32>(f: F) -> u32 {
    helper(|| f())
}
