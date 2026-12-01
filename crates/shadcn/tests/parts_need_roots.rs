//! A part that cannot work without its root, made outside it, reports the
//! error: it names the part, the root it needs and the place in the
//! caller's code that made it (`primitives::context::use_root_at`; K6a).
//!
//! Each test drains the reports, mounts one orphan part (or a part in its
//! outer root and without the inner one it also needs), and asserts the
//! exact list this mount reported.

#![expect(clippy::expect_used, reason = "a scenario that cannot run is a failed test")]

use gui::prelude::*;
use gui::{Element, Scenario, div};
use primitives::context::{MissingRoot, take_missing_roots};
use shadcn::{command_input, command_list};

/// What `make` reported when mounted: drained before, so only this mount's.
fn reports(make: impl Fn() -> Element + Clone + 'static) -> Vec<MissingRoot> {
    take_missing_roots();
    let mut s = Scenario::measuring(make, 400, 300, 1.0).expect("a scenario");
    s.settle().expect("settled");
    take_missing_roots()
}

/// The (part, root) pairs of `got`.
fn pairs(got: &[MissingRoot]) -> Vec<(&str, &str)> {
    got.iter().map(|m| (m.part, m.root)).collect()
}

/// One test per part: made outside its root, the mount reports exactly
/// these (part, root) pairs, and each names this file as where it was made.
macro_rules! needs_root {
    ($($test:ident: [$(($part:expr, $root:expr)),+] => $make:expr;)*) => {$(
        #[test]
        fn $test() {
            let got = reports(|| ($make).into_element());
            assert_eq!(pairs(&got), vec![$(($part, $root)),+]);
            for m in &got {
                assert!(m.at.file().ends_with("parts_need_roots.rs"), "made at the caller's code, not {}", m.at);
            }
        }
    )*};
}

needs_root! {




    a_command_input_outside_a_command_reports_it: [("command_input", "command")] => command_input("");
    a_command_list_outside_a_command_reports_it: [("command_list", "command")] => command_list(Vec::<shadcn::CommandSection>::new(), |_, d| d);








}

/// Two different orphans on one thread are two reports (one per part), and
/// two orphans of one part made at two places are two reports.
#[test]
fn different_orphans_and_different_places_are_each_reported() {
    let got = reports(|| {
        div()
            .child(command_input(""))
            .child(command_list(Vec::<shadcn::CommandSection>::new(), |_, d| d))
            .child(command_input(""))
            .into_element()
    });
    assert_eq!(
        pairs(&got),
        vec![
            ("command_input", "command"),
            ("command_list", "command"),
            ("command_input", "command"),
        ]
    );
    assert_ne!(got[0].at, got[2].at, "one part, two places in the caller's code");
    let again = reports(|| command_input("").into_element());
    assert_eq!(again.len(), 1, "a later mount reports only what it did");
}

/// The report is kept once per (part, root, place): a mount that runs the
/// same orphan's setup again does not report it again.
#[test]
fn an_orphan_is_reported_once_however_often_it_is_set_up() {
    let got = reports(|| {
        let mut parts = div();
        for _ in 0..3 {
            // One place in the source, three instances.
            parts = parts.child(command_input(""));
        }
        parts.into_element()
    });
    assert_eq!(pairs(&got), vec![("command_input", "command")]);
}
