use shadcn::{PanelConstraints, ResizableCx, StepperCx};

fn wrong_parent(split: ResizableCx<'_>, steps: StepperCx<'_>) -> gui::Div {
    steps.group([split.panel(0, PanelConstraints::default(), "panel")])
}

fn main() {}
