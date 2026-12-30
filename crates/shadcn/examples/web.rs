//! WebGPU smoke app. Run the browser check in crates/gui/web.
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub async fn mount(canvas: web_sys::HtmlCanvasElement) -> Result<gui::web::Browser, JsValue> {
    use gui::{
        Signal, Styled, div,
        style::{Display, FlexDirection, Length},
        text, text_bound,
    };
    use shadcn::{ButtonSize, ButtonVariant, button, input, textarea};
    shadcn::web::mount(canvas, || {
        let value = Signal::new(String::new());
        let count = Signal::new(0_u32);
        div()
            .display(Display::Flex)
            .width(Length::Fraction(1.))
            .height(Length::Fraction(1.))
            .background(Some(gui::Color::WHITE))
            .padding(24.0)
            .gap(12.0)
            .flex_direction(FlexDirection::Column)
            .child(input().placeholder("Name").on_change(move |s: String| value.set(s)))
            .child(
                button(ButtonVariant::Default, ButtonSize::Default)
                    .child(text("Count"))
                    .on_click(move |_| count.update(|n| *n = n.saturating_add(1))),
            )
            .child(text_bound(move || format!("{} · {}", value.get(), count.get())))
            .child(div().flex_grow(1.0))
            .child(
                textarea()
                    .placeholder("Message")
                    .on_change(move |s: String| value.set(s)),
            )
    })
    .await
}
fn main() {}
