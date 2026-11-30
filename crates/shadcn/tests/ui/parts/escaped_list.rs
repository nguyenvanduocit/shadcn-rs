use shadcn::TabsCx;

fn misplaced(tabs: TabsCx) {
    let mut saved = None;
    let _ = tabs.list(|l| {
        saved = Some(l);
        vec![l.trigger("a", "First")]
    });
    let _ = saved.map(|list| list.trigger("b", "Outside"));
}

fn main() {}
