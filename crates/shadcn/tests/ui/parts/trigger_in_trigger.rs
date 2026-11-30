use shadcn::TabsListCx;

fn misplaced(list: TabsListCx) {
    let _ = list.trigger("a", "First").child(list.trigger("b", "Second"));
}

fn main() {}
