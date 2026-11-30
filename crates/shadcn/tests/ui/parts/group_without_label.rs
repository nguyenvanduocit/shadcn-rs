use shadcn::ContentCx;

fn misplaced(content: ContentCx<Option<String>>) {
    let _ = content.group(|_| [gui::div()]);
}

fn main() {}
