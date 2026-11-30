use primitives::avatar::ImageLoad;

fn main() {
    let _ = gui::div().child(shadcn::avatar_image(ImageLoad::Pending));
}
