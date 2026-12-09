//! The scan against its fixtures: the accepted shapes pass, each deliberately broken variant fails.

use std::path::{Path, PathBuf};

use edgescan::{Allowed, Finding, Rule, Stats, judge, parse_allow, scan_crate};

fn fixture(name: &str) -> (Vec<Finding>, Stats) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut stats = Stats::default();
    let found = scan_crate(&dir.join(name).join("lib.rs"), &dir, &mut stats).unwrap_or_else(|e| panic!("{e}"));
    (found, stats)
}

fn has(found: &[Finding], item: &str, rule: Rule) -> bool {
    found.iter().any(|f| f.item == item && f.rule == rule)
}

#[test]
fn accepted_shells_pass() {
    let (found, stats) = fixture("shell");
    assert!(found.is_empty(), "the accepted shapes were flagged: {found:#?}");
    // on_click, with, with_inner: generic over a closure; on_click_rc, plain: not; the cfg(test) module is skipped.
    assert_eq!((stats.fns, stats.edge_fns), (5, 3), "{stats:?}");
}

#[test]
fn broken_variants_fail() {
    let (found, stats) = fixture("broken");
    assert_eq!(stats.files, 2, "the child module was not walked: {stats:?}");
    assert!(
        has(&found, "Node::on_click", Rule::Fat),
        "fat handler body not caught: {found:#?}"
    );
    assert!(
        has(&found, "read", Rule::Closure),
        "closure handed to a generic fn not caught: {found:#?}"
    );
    assert!(
        has(&found, "child", Rule::Closure),
        "let-bound closure in an element-generic fn not caught: {found:#?}"
    );
    // The engine's own `with` is a one-line shell: not flagged.
    assert!(
        !found.iter().any(|f| f.item == "with" || f.item == "with_build"),
        "{found:#?}"
    );
    let verdict = judge(found, &[]);
    assert_eq!(verdict.violations.len(), 3, "{:#?}", verdict.violations);
}

fn flagged(found: &[Finding], name: &str) -> bool {
    found
        .iter()
        .any(|f| f.item == name || f.item.ends_with(&format!("::{name}")))
}

#[test]
fn r2_item1_cfg_hides_only_test_only_code() {
    let (miss, _) = fixture("r2miss");
    assert!(
        flagged(&miss, "cfg_not_any"),
        "cfg(not(any(test, ..))) was skipped: {miss:#?}"
    );
    assert!(
        flagged(&miss, "cfg_any_debug"),
        "cfg(any(test, debug_assertions)) was skipped: {miss:#?}"
    );
    let (clean, _) = fixture("r2clean");
    assert!(
        !flagged(&clean, "cfg_test") && !flagged(&clean, "cfg_all_test"),
        "{clean:#?}"
    );
}

#[test]
fn r2_item2_method_where_bounds_the_impl_parameter() {
    let (miss, _) = fixture("r2miss");
    assert!(
        flagged(&miss, "run"),
        "a method-level `where F: Fn` on the impl's F was missed: {miss:#?}"
    );
}

#[test]
fn r2_item3_closure_handoff_shapes() {
    let (miss, _) = fixture("r2miss");
    for name in [
        "by_ref",
        "by_ref_mut",
        "by_ref_let",
        "wrapped_some",
        "in_tuple",
        "inner",
    ] {
        assert!(flagged(&miss, name), "{name} was missed: {miss:#?}");
    }
    let (clean, _) = fixture("r2clean");
    assert!(!flagged(&clean, "tuple_struct"), "tuple_struct was flagged: {clean:#?}");
}

#[test]
fn r3_item1_borrowed_closure_literal_is_handed_on() {
    let (miss, _) = fixture("r3miss");
    for name in ["borrowed_literal", "borrowed_mut_literal", "dyn_thunk"] {
        assert!(
            miss.iter().any(|f| f.item == name && f.rule == Rule::Closure),
            "{name} was missed: {miss:#?}"
        );
    }
}

#[test]
fn r3_item2_same_trait_name_in_sibling_modules_gets_two_keys() {
    let (miss, _) = fixture("r3miss");
    let reads: Vec<&Finding> = miss.iter().filter(|f| f.item.ends_with("::read")).collect();
    assert_eq!(reads.len(), 2, "{miss:#?}");
    assert_ne!(reads[0].item, reads[1].item, "two `Read` impls share one key");
    let rows = format!(
        "r3miss/lib.rs\t{}\tclosure\tkeeps exactly one of the two impls\n",
        reads[0].item
    );
    let allow = parse_allow(&rows).unwrap_or_else(|e| panic!("{e}"));
    let v = judge(reads.into_iter().cloned().collect(), &allow);
    assert_eq!((v.kept, v.violations.len()), (1, 1));
}

#[test]
fn r2_item4_shadowed_let_is_not_a_closure() {
    let (clean, _) = fixture("r2clean");
    assert!(!flagged(&clean, "shadowed") && !flagged(&clean, "scoped"), "{clean:#?}");
}

#[test]
fn r2_item5_std_adapters_are_not_handoffs() {
    let (clean, _) = fixture("r2clean");
    assert!(!flagged(&clean, "adapters"), "{clean:#?}");
    assert!(clean.is_empty(), "the clean fixture has findings: {clean:#?}");
}

#[test]
fn r2_item6_keep_key_tells_impls_apart() {
    let (miss, _) = fixture("r2miss");
    let gos: Vec<&Finding> = miss.iter().filter(|f| f.item.ends_with("go")).collect();
    assert_eq!(gos.len(), 2, "{miss:#?}");
    assert_ne!(gos[0].item, gos[1].item, "two impls share one key");
    let rows = format!(
        "r2miss/lib.rs\t{}\tclosure\tkeeps exactly one of the two impls\n",
        gos[0].item
    );
    let allow = parse_allow(&rows).unwrap_or_else(|e| panic!("{e}"));
    let v = judge(gos.into_iter().cloned().collect(), &allow);
    assert_eq!((v.kept, v.violations.len()), (1, 1));
}

#[test]
fn r2_item7_cfg_attr_path_scans_what_exists() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut stats = Stats::default();
    let found = scan_crate(&dir.join("cfgattr/lib.rs"), &dir, &mut stats).unwrap_or_else(|e| panic!("{e}"));
    assert!(flagged(&found, "fat_on_unix"), "{found:#?}");
    assert!(
        format!("{stats:?}").contains("plat_other.rs"),
        "no warning for the missing branch: {stats:?}"
    );
    // A missing module without any cfg stays a hard error.
    let mut stats = Stats::default();
    assert!(scan_crate(&dir.join("cfgattr/missing_root.txt"), &dir, &mut stats).is_err());
}

#[test]
fn allowlist_keeps_ratchets_and_goes_stale() {
    let (found, _) = fixture("broken");
    let path = PathBuf::from("broken/lib.rs").to_string_lossy().into_owned();
    let rows = format!(
        "# comment\n{path}\tread\tclosure\tkept on purpose for this test\n{path}\t*\tdebt=2\tpre-scan sites for this test\n\
         {path}\tgone\tfat\ta row that matches nothing goes stale\n"
    );
    let allow = parse_allow(&rows).unwrap_or_else(|e| panic!("{e}"));
    assert!(matches!(allow[1].what, Allowed::Debt(2)));
    let verdict = judge(found.clone(), &allow);
    assert!(verdict.violations.is_empty(), "{:#?}", verdict.violations);
    assert_eq!((verdict.kept, verdict.debt), (1, 2));
    assert_eq!(verdict.stale.len(), 1, "the unmatched keep row is not stale");
    assert!(verdict.lower.is_empty());

    // One more finding than the debt allows fails every finding of the file.
    let tight = parse_allow(&format!("{path}\t*\tdebt=2\tpre-scan sites for this test\n")).unwrap_or_default();
    assert_eq!(judge(found.clone(), &tight).violations.len(), 3);
    // Fewer asks for the count to be lowered, without failing.
    let loose = parse_allow(&format!("{path}\t*\tdebt=5\tpre-scan sites for this test\n")).unwrap_or_default();
    let v = judge(found, &loose);
    assert!(v.violations.is_empty() && v.stale.is_empty() && v.lower.len() == 1);

    assert!(
        parse_allow(&format!("{path}\tread\tclosure\tshort\n")).is_err(),
        "a row without a reason passed"
    );
    assert!(parse_allow(&format!("{path}\tread\tdebt=1\tdebt must name the file with *\n")).is_err());
}
