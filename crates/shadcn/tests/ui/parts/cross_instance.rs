use shadcn::TabsCx;

fn misplaced(outer: TabsCx, inner: TabsCx) {
    let _ = outer.list(|outside| {
        let _ = inner.list(|_| vec![outside.trigger("wrong", "Outer trigger")]);
        vec![outside.trigger("right", "Outer trigger")]
    });
}

fn main() {}
