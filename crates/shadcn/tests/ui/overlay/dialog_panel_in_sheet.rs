fn main() {
    let _ = shadcn::dialog("First", |dialog| {
        let _ = shadcn::sheet(shadcn::SheetSide::Right, "Second", |_sheet| dialog);
        unreachable!()
    });
}
