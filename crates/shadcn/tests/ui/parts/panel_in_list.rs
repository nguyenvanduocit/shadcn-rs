use shadcn::TabsCx;

fn misplaced(tabs: TabsCx) {
    let _ = tabs.list(|_| vec![tabs.content("account")]);
}

fn main() {}
