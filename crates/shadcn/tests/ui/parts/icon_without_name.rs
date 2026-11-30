use gui::{Icon, icon};
use shadcn::TabsListCx;

fn misplaced(list: TabsListCx) {
    let _ = list.trigger("settings").child(icon(Icon::Check));
}

fn main() {}
