use shadcn::*;

fn wrong_group<'outer, 'inner>(
    outer: NavigationPanel<'outer>,
    inner: NavigationPanel<'inner>,
) -> NavigationPanelPart<'inner> {
    let misplaced = outer.link(navigation_menu_link(false, |()| {}).child("Wrong owner"));
    inner.group(gui::div(), [misplaced])
}

fn main() {
    let _outer = navigation_menu_content().body(|outer| {
        let misplaced = outer.link(navigation_menu_link(false, |()| {}).child("Wrong owner"));
        navigation_menu().default_value("inner").child(navigation_menu_list().child(
            navigation_menu_item("inner")
                .child(navigation_menu_trigger("Inner"))
                .child(navigation_menu_content().child(misplaced)),
        ))
    });
}
