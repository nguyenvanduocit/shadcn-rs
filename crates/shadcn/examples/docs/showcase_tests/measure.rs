use super::*;
/// Counts include dispatch and the following real frame.
#[derive(Default)]
struct Work {
    setups: u64,
    unmounts: u64,
    bindings: u64,
    alloc: u64,
}

impl Work {
    fn step(&mut self, s: &mut Scenario, edit: impl FnOnce(&mut Scenario)) {
        let before = gui::component::stats();
        let (report, heap) = gui::heap::measure(|| {
            edit(s);
            s.frame("edit").expect("frame")
        });
        let after = gui::component::stats();
        self.setups = self
            .setups
            .checked_add(after.setups.checked_sub(before.setups).expect("monotonic setups"))
            .expect("setup count");
        self.unmounts = self
            .unmounts
            .checked_add(after.unmounts.checked_sub(before.unmounts).expect("monotonic unmounts"))
            .expect("unmount count");
        self.bindings = self.bindings.checked_add(report.bindings).expect("binding count");
        self.alloc = self
            .alloc
            .checked_add(heap.expect("counting allocator").allocations)
            .expect("allocation count");
        assert!(!report.setups.contains(&"docs-shell"), "shell remounted");
    }

    fn print(&self, case: &str) {
        println!(
            "\nDOCS-MEASURE {case}: setups {} unmounts {} bindings {} alloc {}",
            self.setups, self.unmounts, self.bindings, self.alloc
        );
    }
}

fn measure_table(rows: u32, print: bool) -> [u64; 2] {
    let mut s = Scenario::measuring(
        move || gui::component::once::component(move || crate::showcase::data::body(rows)).into_element(),
        SIZE.0,
        SIZE.1,
        1.0,
    )
    .expect("table");
    settle(&mut s);
    let mut sort = Work::default();
    sort.step(&mut s, |s| s.click_text("Name").expect("sort"));
    assert!(shows(&s, "Name ↑"));
    click_named(&mut s, "filter");
    let mut filter = Work::default();
    filter.step(&mut s, |s| s.type_text("Olivia Smith"));
    assert!(built_rows(&s) > 0 && built_rows(&s) < 100);
    let visible = table_rows(&s);
    assert!(!visible.is_empty() && visible.iter().all(|row| row[1] == "Olivia Smith"));
    let row = visible[0][2].clone();
    let mut dialog = Work::default();
    dialog.step(&mut s, |s| s.click_text(&row).expect("row"));
    assert!(shows(&s, "Close"));
    dialog.step(&mut s, |s| s.press(NamedKey::Escape, Modifiers::default()));
    assert!(!shows(&s, "Close"));

    let counts = [sort.alloc, filter.alloc];
    if print {
        sort.print("sort");
        filter.print("filter");
        dialog.print("dialog");
    }
    counts
}
#[test]
#[ignore = "score.py --measure"]
fn docs_measure() {
    let docs = std::rc::Rc::<dyn Fn() -> gui::Element>::from(crate::docs::app());
    let mut s = Scenario::measuring(move || docs(), 1440, 900, 1.0).expect("docs");
    assert!(s.frame("mount").expect("mount").setups.contains(&"docs-shell"));
    let mut nav = Work::default();
    nav.step(&mut s, |s| s.click_text("Theming").expect("route"));
    assert!(text_in(&s, "docs-header").contains("Theming"));
    nav.print("navigate");
    settle(&mut s);
    let mut steady = Work::default();
    steady.step(&mut s, |_| {});
    assert_eq!(steady.bindings, 0);
    steady.print("steady");
    search_page(&mut s, "Form");
    click_text(&mut s, "Member profile");
    named_click(&mut s, "name");
    let mut typing = Work::default();
    typing.step(&mut s, |s| s.type_text("A"));
    assert!(shows(&s, "A"));
    assert_eq!((typing.setups, typing.unmounts, typing.bindings), (0, 0, 0));
    typing.print("type");
    drop(s);
    // The view scans records for matches. Its allocation count must be
    // identical at both scales, independently of which visible rows move.
    let all = every_customer();
    for query in ["", "Olivia Smith"] {
        let allocations = |records: &[Customer]| {
            let (_, heap) = gui::heap::measure(|| {
                crate::showcase::data::shown(
                    records,
                    query,
                    crate::showcase::data::Sort {
                        column: crate::showcase::data::Column::Name,
                        ascending: true,
                    },
                )
            });
            heap.expect("counting allocator").allocations
        };
        assert_eq!(allocations(&all[..10_000]), allocations(&all));
    }
    let small = measure_table(10_000, false);
    let large = measure_table(ROWS, true);
    for (a, b) in small.into_iter().zip(large) {
        assert!(a.abs_diff(b) < 1000, "viewport work changed with row count: {a} -> {b}");
    }
}
