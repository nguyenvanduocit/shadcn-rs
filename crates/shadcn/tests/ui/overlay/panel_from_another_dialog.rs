fn main() {
    let _ = shadcn::dialog("First", |first| {
        let _ = shadcn::dialog("Second", |_second| first);
        unreachable!()
    });
}
