use shadcn::{CarouselCx, CarouselTrackCx};

fn wrong_parent(root: CarouselCx<'_>, track: CarouselTrackCx<'_>) -> gui::Div {
    root.region(|d| d, [track.item(|slide| slide)])
}

fn main() {}
