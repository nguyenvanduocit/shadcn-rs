//! Model parameters: presets and sliders, the compact side panel, controlled with the request body, the states.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div, text_bound};

use super::{labelled, stack};
use crate::gallery::{example, page_frame};
use crate::playground::{
    ModelParameterConfig, ModelParameterField, ModelParametersDensity, ModelParametersPartial, ModelParametersValue,
    model_parameters, show_stop,
};
use crate::theme::use_chatcn;

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let value = Signal::new(
            ModelParametersValue::default()
                .temperature(0.7)
                .max_tokens(16_000)
                .stop(vec!["</answer>".to_owned()]),
        );
        let body = move || {
            let v = value.get();
            let stop: Vec<String> = v.stop.iter().map(|s| format!("\"{}\"", show_stop(s))).collect();
            format!(
                "{{\n  \"temperature\": {:.2},\n  \"top_p\": {:.2},\n  \"max_tokens\": {},\n  \"frequency_penalty\": {:.2},\n  \"presence_penalty\": {:.2},\n  \"stop\": [{}]\n}}",
                v.temperature,
                v.top_p,
                v.max_tokens,
                v.frequency_penalty,
                v.presence_penalty,
                stop.join(", ")
            )
        };
        let panel = |inner: Element| {
            div()
                .width(pct(100.0))
                .max_width(384.0)
                .padding(16.0)
                .radius(move || c.get().radius.lg)
                .background(move || c.get().card)
                .border(1.0)
                .border_color(move || c.get().border)
                .child(inner)
        };
        let controlled = div()
            .display(Display::Flex)
            .gap(16.0)
            .flex_wrap(true)
            .child(panel(model_parameters().value(value).into_element()))
            .child(
                div()
                    .padding(12.0)
                    .radius(move || c.get().radius.md)
                    .background(move || c.get().bg_subtle)
                    .font_family(move || c.mono())
                    .text_size(12.0)
                    .child(text_bound(body).named("model-parameters-body")),
            );
        let states = stack(20.0)
            .child(labelled(
                "Defaults, nothing modified",
                panel(
                    model_parameters()
                        .presets(None)
                        .parameters(vec![
                            ModelParameterField::Temperature,
                            ModelParameterField::TopP,
                            ModelParameterField::MaxTokens,
                        ])
                        .into_element(),
                ),
            ))
            .child(labelled(
                "Reasoning model: sampling is fixed",
                panel(
                    model_parameters()
                        .presets(None)
                        .parameters(vec![
                            ModelParameterField::Temperature,
                            ModelParameterField::TopP,
                            ModelParameterField::MaxTokens,
                        ])
                        .default_value(ModelParametersPartial::default().max_tokens(Some(32_000)))
                        .config(vec![
                            (
                                ModelParameterField::Temperature,
                                ModelParameterConfig::default()
                                    .disabled(true)
                                    .disabled_reason(Some("Fixed at 1 for reasoning models.".to_owned())),
                            ),
                            (ModelParameterField::TopP, ModelParameterConfig::default().disabled(true)),
                        ])
                        .into_element(),
                ),
            ))
            .child(labelled(
                "Disabled while a run is in progress",
                panel(
                    model_parameters()
                        .parameters(vec![
                            ModelParameterField::Temperature,
                            ModelParameterField::MaxTokens,
                            ModelParameterField::Stop,
                        ])
                        .default_value(
                            ModelParametersPartial::default().stop(Some(vec!["\n\nHuman:".to_owned(), "###".to_owned()])),
                        )
                        .disabled(true)
                        .into_element(),
                ),
            ));
        page_frame(
            "Model parameters",
            "Sampling controls for prompt playgrounds: temperature, top P, max output tokens, penalties and stop \
             sequences, with presets, reset, help, typed values and a modified dot.",
            [
                example(
                    "Model parameters",
                    panel(
                        model_parameters()
                            .default_value(
                                ModelParametersPartial::default()
                                    .temperature(Some(0.7))
                                    .max_tokens(Some(16_000))
                                    .stop(Some(vec!["</answer>".to_owned()])),
                            )
                            .into_element(),
                    ),
                ),
                example(
                    "Compact side panel",
                    panel(
                        model_parameters()
                            .density(ModelParametersDensity::Compact)
                            .parameters(vec![
                                ModelParameterField::Temperature,
                                ModelParameterField::TopP,
                                ModelParameterField::MaxTokens,
                                ModelParameterField::Stop,
                            ])
                            .defaults(ModelParametersPartial::default().max_tokens(Some(8_192)))
                            .config(vec![
                                (ModelParameterField::Temperature, ModelParameterConfig::default().max(Some(1.0))),
                                (ModelParameterField::MaxTokens, ModelParameterConfig::default().max(Some(64_000.0))),
                            ])
                            .into_element(),
                    ),
                ),
                example("Controlled", controlled),
                example("States", states),
            ],
        )
    })
    .into_element()
}

/// The demo, a preset pressed.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    crate::gallery::click_named(s, "model-parameters-preset")?;
    s.frame("precise")?;
    Ok(())
}
