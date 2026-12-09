//! The ToolCall renderer for image-generation providers.
use super::image_generation::{GeneratedImage, GenerationStatus, ImageGenerationProps, image_generation};
use super::image_loader::{MediaRatio, column};
use crate::agents::{ToolCallProps, ToolRenderers, ToolSource, tool_call};
use crate::{Json, ToolDisplayState, read};
use gui::component::{once::component, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Computed, Element, Icon, text_bound};

/// Inputs and actions for this component.
#[non_exhaustive]
#[derive(Clone)]
pub struct ToolImageGenProps {
    /// Call.
    pub call: ToolSource,
    /// Prompt.
    pub prompt: Value<Option<String>>,
    /// Revised prompt.
    pub revised_prompt: Value<Option<String>>,
    /// Images.
    pub images: Value<Option<Vec<GeneratedImage>>>,
    /// Count.
    pub count: Value<Option<usize>>,
    /// Aspect ratio.
    pub aspect_ratio: Value<Option<MediaRatio>>,
    /// Progress.
    pub progress: Value<Option<f32>>,
    /// Blocked.
    pub blocked: Value<bool>,
    /// On upscale.
    pub on_upscale: Option<Callback<(GeneratedImage, usize)>>,
    /// On vary.
    pub on_vary: Option<Callback<(GeneratedImage, usize)>>,
    /// On use as reference.
    pub on_use_as_reference: Option<Callback<(GeneratedImage, usize)>>,
    /// Open.
    pub open: Bind<bool>,
}
impl Default for ToolImageGenProps {
    fn default() -> Self {
        Self {
            call: ToolSource::new(|| ToolCallProps::new("generate_image", ToolDisplayState::InputAvailable)),
            prompt: Value::Fixed(None),
            revised_prompt: Value::Fixed(None),
            images: Value::Fixed(None),
            count: Value::Fixed(None),
            aspect_ratio: Value::Fixed(None),
            progress: Value::Fixed(None),
            blocked: Value::Fixed(false),
            on_upscale: None,
            on_vary: None,
            on_use_as_reference: None,
            open: Bind::default_value(true),
        }
    }
}
impl ToolImageGenProps {
    setters!(call: ToolSource, open: Bind<bool>);
    /// Bind prompt to a value or getter.
    #[must_use]
    pub fn prompt<M>(mut self, value: impl IntoValue<Option<String>, M>) -> Self {
        self.prompt = value.into_value();
        self
    }

    /// Bind revised prompt to a value or getter.
    #[must_use]
    pub fn revised_prompt<M>(mut self, value: impl IntoValue<Option<String>, M>) -> Self {
        self.revised_prompt = value.into_value();
        self
    }

    /// Bind images to a value or getter.
    #[must_use]
    pub fn images<M>(mut self, value: impl IntoValue<Option<Vec<GeneratedImage>>, M>) -> Self {
        self.images = value.into_value();
        self
    }

    /// Bind count to a value or getter.
    #[must_use]
    pub fn count<M>(mut self, value: impl IntoValue<Option<usize>, M>) -> Self {
        self.count = value.into_value();
        self
    }

    /// Bind aspect ratio to a value or getter.
    #[must_use]
    pub fn aspect_ratio<M>(mut self, value: impl IntoValue<Option<MediaRatio>, M>) -> Self {
        self.aspect_ratio = value.into_value();
        self
    }

    /// Bind progress to a value or getter.
    #[must_use]
    pub fn progress<M>(mut self, value: impl IntoValue<Option<f32>, M>) -> Self {
        self.progress = value.into_value();
        self
    }

    /// Bind blocked to a value or getter.
    #[must_use]
    pub fn blocked<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.blocked = value.into_value();
        self
    }

    /// Register the upscale handler.
    #[must_use]
    pub fn on_upscale(mut self, f: impl Fn((GeneratedImage, usize)) + 'static) -> Self {
        self.on_upscale = Some(Callback::from(f));
        self
    }

    /// Register the vary handler.
    #[must_use]
    pub fn on_vary(mut self, f: impl Fn((GeneratedImage, usize)) + 'static) -> Self {
        self.on_vary = Some(Callback::from(f));
        self
    }

    /// Register the use as reference handler.
    #[must_use]
    pub fn on_use_as_reference(mut self, f: impl Fn((GeneratedImage, usize)) + 'static) -> Self {
        self.on_use_as_reference = Some(Callback::from(f));
        self
    }
}
impl ToolImageGenProps {
    /// Start with the disclosure open or closed.
    pub fn default_open(mut self, value: bool) -> Self {
        self.open = self.open.with_default(value);
        self
    }
    /// Observe disclosure changes.
    pub fn on_open_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.open = self.open.on_change(f);
        self
    }
}

fn string(input: &Option<Json>, key: &str) -> Option<String> {
    input.as_ref()?.get(key)?.as_str().map(str::to_owned)
}

fn digit(byte: u8) -> Option<u8> {
    match byte {
        b'A'..=b'Z' => Some(byte - b'A'),
        b'a'..=b'z' => Some(byte - b'a' + 26),
        b'0'..=b'9' => Some(byte - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

// Only decode bounded PNG payloads. Remote and other image encodings are
// handed to the host through GeneratedImage's URL or supplied pixels.
fn png_from_base64(text: &str) -> Option<gui::ImageSource> {
    if text.len() > 24 * 1024 * 1024 || text.len() % 4 != 0 {
        return None;
    }
    let mut bytes = Vec::with_capacity(text.len() / 4 * 3);
    let mut blocks = text.as_bytes().chunks_exact(4).peekable();
    while let Some(block) = blocks.next() {
        let [a, b, c, d] = block else {
            return None;
        };
        let (a, b) = (digit(*a)?, digit(*b)?);
        bytes.push(a << 2 | b >> 4);
        if *c == b'=' {
            if *d != b'=' || blocks.peek().is_some() {
                return None;
            }
            break;
        }
        let c = digit(*c)?;
        bytes.push(b << 4 | c >> 2);
        if *d == b'=' {
            if blocks.peek().is_some() {
                return None;
            }
            break;
        }
        bytes.push(c << 6 | digit(*d)?);
    }
    if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") || bytes.get(12..16) != Some(b"IHDR") {
        return None;
    }
    let w = u32::from_be_bytes(bytes.get(16..20)?.try_into().ok()?);
    let h = u32::from_be_bytes(bytes.get(20..24)?.try_into().ok()?);
    if w == 0 || h == 0 || w > 4096 || h > 4096 {
        return None;
    }
    gui::ImageSource::from_png(&bytes)
}

fn image_part(value: &Json, index: usize) -> Option<GeneratedImage> {
    let url = value
        .as_str()
        .or_else(|| value.get("url").and_then(Json::as_str))
        .or_else(|| value.get("src").and_then(Json::as_str));
    let embedded = value
        .get("b64_json")
        .and_then(Json::as_str)
        .or_else(|| url.and_then(|url| url.strip_prefix("data:image/png;base64,")));
    let src = embedded.and_then(png_from_base64);
    if src.is_none() && url.is_none() && embedded.is_none() {
        return None;
    }
    let preview = value
        .get("previewSrc")
        .and_then(Json::as_str)
        .and_then(|v| v.strip_prefix("data:image/png;base64,"))
        .and_then(png_from_base64);
    let (width, height) = src.as_ref().map_or((None, None), |p| {
        let (w, h) = p.size();
        (Some(w), Some(h))
    });
    Some(GeneratedImage {
        id: value
            .get("id")
            .and_then(Json::as_str)
            .map_or_else(|| format!("variation-{index}"), str::to_owned),
        src,
        preview_src: preview,
        url: url.filter(|u| !u.starts_with("data:")).map(str::to_owned),
        alt: value.get("alt").and_then(Json::as_str).unwrap_or_default().to_owned(),
        width,
        height,
        filename: value.get("filename").and_then(Json::as_str).map(str::to_owned),
        progress: None,
    })
}

fn decode(output: &Option<Json>) -> Vec<GeneratedImage> {
    let Some(value) = output else {
        return Vec::new();
    };
    if let Some(items) = value
        .as_array()
        .or_else(|| value.get("images").and_then(Json::as_array))
        .or_else(|| value.get("data").and_then(Json::as_array))
    {
        items
            .iter()
            .take(4)
            .enumerate()
            .filter_map(|(i, v)| image_part(v, i))
            .collect()
    } else {
        image_part(value, 0).into_iter().collect()
    }
}
fn refused(p: &ToolCallProps) -> bool {
    p.state == ToolDisplayState::OutputDenied
        || p.error_text.as_ref().is_some_and(|s| {
            let s = s.to_ascii_lowercase();
            ["moderation", "content policy", "content_policy", "safety system"]
                .into_iter()
                .any(|marker| s.contains(marker))
        })
}
fn state(p: &ToolCallProps, blocked: bool) -> GenerationStatus {
    if blocked || refused(p) {
        return GenerationStatus::Blocked;
    }
    match p.state {
        ToolDisplayState::InputStreaming | ToolDisplayState::ApprovalRequested => GenerationStatus::Queued,
        ToolDisplayState::InputAvailable | ToolDisplayState::ApprovalResponded => GenerationStatus::Generating,
        ToolDisplayState::OutputAvailable => GenerationStatus::Done,
        ToolDisplayState::OutputError | ToolDisplayState::Cancelled => GenerationStatus::Failed,
        ToolDisplayState::OutputDenied => GenerationStatus::Blocked,
    }
}

/// Build this tool's disclosure and its image-generation view.
pub fn tool_image_gen(p: ToolImageGenProps) -> Element {
    component(move || {
        let source = p.call.clone();
        let head = p.clone();
        let call = p.call.clone();
        let progress = p.clone();
        let decoded = Computed::new({
            let src = p.call.clone();
            move || src.get().output
        });
        let images = Computed::new(move || decoded.with(decode));
        tool_call(move || {
            let mut call = source.get();
            call.title = Some("Generate image".to_owned());
            call.icon = Some(Icon::Image);
            call.detail = read(&head.prompt).or_else(|| string(&call.input, "prompt"));
            if read(&head.blocked) || refused(&call) {
                call.state = ToolDisplayState::OutputDenied;
                call.error_text = None;
            }
            call
        })
        .with_bind(p.open.clone())
        .view(move || {
            let (mode, caption, original, revised, opts, bindings) =
                (p.clone(), p.clone(), p.clone(), p.clone(), p.clone(), p.clone());
            let mark = move || read(&revised.revised_prompt).or_else(|| string(&decoded.get(), "revised_prompt"));
            let described = mark.clone();
            let current = move || {
                read(&original.prompt)
                    .or_else(|| string(&original.call.get().input, "prompt"))
                    .unwrap_or_default()
            };
            let compare = current.clone();
            let (revised_text, speed, count, ratio, blocked) =
                (mark.clone(), progress.clone(), opts.clone(), opts.clone(), call.clone());
            let err = call.clone();
            let mut params = ImageGenerationProps::default()
                .show_prompt(false)
                .status(move || state(&mode.call.get(), read(&mode.blocked)))
                .prompt(move || {
                    read(&caption.prompt)
                        .or_else(|| string(&caption.call.get().input, "prompt"))
                        .unwrap_or_default()
                })
                .images(move || read(&bindings.images).unwrap_or_else(|| images.get()))
                .count(move || {
                    read(&count.count).or_else(|| {
                        count
                            .call
                            .get()
                            .input
                            .as_ref()?
                            .get("n")?
                            .as_u64()
                            .and_then(|n| usize::try_from(n).ok())
                    })
                })
                .aspect_ratio(move || {
                    read(&ratio.aspect_ratio)
                        .or_else(|| {
                            let input = ratio.call.get().input;
                            string(&input, "aspect_ratio")
                                .or_else(|| string(&input, "size"))
                                .and_then(|s| MediaRatio::parse(&s))
                        })
                        .unwrap_or_default()
                })
                .progress(move || {
                    read(&speed.progress).or_else(|| {
                        let output = speed.call.get().output?;
                        let value = output.get("progress")?.as_f64()?;
                        value.to_string().parse().ok()
                    })
                })
                .error_text(move || {
                    err.get()
                        .error_text
                        .unwrap_or_else(|| "Image generation stopped. Try again.".to_owned())
                })
                .blocked_text(move || {
                    if refused(&blocked.get()) {
                        "The provider declined this prompt. Revise it and try again.".to_owned()
                    } else {
                        "This image was not created.".to_owned()
                    }
                });
            params.on_upscale = p.on_upscale.clone();
            params.on_vary = p.on_vary.clone();
            params.on_use_as_reference = p.on_use_as_reference.clone();
            column(8.0)
                .named("tool-image-gen")
                .child(image_generation(params))
                .child(show(
                    move || described().is_some_and(|s| s != compare()),
                    move || {
                        let copy = revised_text.clone();
                        text_bound(move || format!("Revised prompt · {}", copy().unwrap_or_default()))
                            .named("tool-image-gen-revised")
                            .text_size(12.0)
                    },
                ))
        })
        .into_element()
    })
    .into_element()
}

/// The names used by common image-generation tool providers.
pub fn tool_image_gen_renderers() -> ToolRenderers {
    ToolRenderers::new().with_names(
        &[
            "generate_image",
            "image_generation",
            "create_image",
            "text_to_image",
            "dall_e",
        ],
        |call| tool_image_gen(ToolImageGenProps::default().call(call)),
    )
}
