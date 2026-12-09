//! Item 7: a module whose file comes from `cfg_attr(.., path = ..)`. The `unix` branch exists, the other does
//! not, and there is no default `plat.rs`: the scan reads what exists and warns about the rest.

#[cfg_attr(unix, path = "plat_unix.rs")]
#[cfg_attr(not(unix), path = "plat_other.rs")]
mod plat;

pub use plat::fat_on_unix;
