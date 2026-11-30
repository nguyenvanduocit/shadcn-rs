use shadcn::ContentCx;

fn misplaced(content: ContentCx<Option<String>>) {
    let _ = content.label("Fruit");
}

fn main() {}
