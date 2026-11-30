use shadcn::{BreadcrumbCx, BreadcrumbList};

fn wrong_parent<'a, 'b>(left: BreadcrumbCx<'a>, right: BreadcrumbCx<'b>) -> BreadcrumbList<'a> {
    left.list().child(right.item())
}

fn main() {}
