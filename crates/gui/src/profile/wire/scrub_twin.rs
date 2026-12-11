// A body made in this file. `tests.rs` includes it twice, once by a relative
// and once by an absolute path, so its call sites carry two raw spellings of
// one file that scrub to one path (D395 §3: one site, one code).

pub(super) fn card() -> crate::ComponentElement {
    super::through(super::scrub_page)
}

pub(super) fn at() -> &'static std::panic::Location<'static> {
    super::here()
}
