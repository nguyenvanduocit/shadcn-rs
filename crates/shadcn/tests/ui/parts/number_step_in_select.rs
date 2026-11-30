fn main() {
    let value = gui::Signal::new(None::<String>);
    let _ = shadcn::select(value, |select| {
        select.increment();
        vec![]
    });
}
