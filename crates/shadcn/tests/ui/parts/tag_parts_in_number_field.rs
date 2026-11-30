fn main() {
    let _ = shadcn::number_field("Price", |parts| {
        parts.delete();
    });
}
