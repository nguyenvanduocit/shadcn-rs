use std::sync::Arc;

fn main() {
    let sections = Arc::new(Vec::<shadcn::CommandSection>::new());
    let items = shadcn::combobox_items(sections, |_, row, _| row);
    let _ = gui::div().child(items);
}
