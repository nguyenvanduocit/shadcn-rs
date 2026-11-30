use shadcn::SidebarCx;

fn wrong_parent<'a, 'b>(left: SidebarCx<'a>, right: SidebarCx<'b>) -> gui::Div {
    left.layout(|d| d, [right.inset(|d| d)])
}

fn main() {}
