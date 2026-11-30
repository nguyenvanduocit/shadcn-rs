use shadcn::CalendarHeadingCx;

fn wrong_parent<'a, 'b>(left: CalendarHeadingCx<'a>, right: CalendarHeadingCx<'b>) -> gui::Div {
    left.row([right.month_select()])
}

fn main() {}
