use shadcn::{TabsCx, TabsListCx};

fn misplaced(tabs: TabsCx, list: TabsListCx) {
    let _ = list.trigger("a", "First").child(tabs.content("b"));
}

fn main() {}
