use shadcn::CollapsibleCx;

fn wrong_parent<'outer, 'inner>(outer: CollapsibleCx<'outer>, inner: CollapsibleCx<'inner>) -> gui::Div {
    inner.column([outer.content("outer panel")])
}

fn main() {}
