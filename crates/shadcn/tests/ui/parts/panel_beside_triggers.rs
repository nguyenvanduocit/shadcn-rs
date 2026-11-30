use shadcn::TabsCx;

fn misplaced(tabs: TabsCx) {
    let _ = tabs.list(|l| vec![l.trigger("a", "First")]).child(tabs.content("a"));
}

fn main() {}
