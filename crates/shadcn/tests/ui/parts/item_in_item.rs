use shadcn::ContentCx;

fn misplaced(c: ContentCx<Option<String>>) {
    let _ = c.item("a", "First").child(c.item("b", "Second"));
}

fn main() {}
