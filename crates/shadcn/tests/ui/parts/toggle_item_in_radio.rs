use gui::IntoElement;

fn main() {
    let _ = shadcn::radio_group()
        .item("plan", |_, _| shadcn::toggle_group_item("bold"))
        .into_element();
}
