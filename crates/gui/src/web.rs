//! Single-threaded browser host. The caller owns requestAnimationFrame and DOM listeners.
use crate::{
    IntoElement, Key, KeyEvent, Modifiers, NamedKey,
    app::Pipeline,
    compositor::{
        Compose, Headless,
        input_log::{Event, from_typed},
    },
    gpu::GpuRenderer,
    inspect::FrameReport,
    layer::PointerButton,
    text::Glyphs,
    window::Input,
};
use gui_display::typing::{Doc, Field, from_utf16, to_utf16};
use wasm_bindgen::prelude::*;

pub(crate) mod files;

/// A mounted GUI tree and its WebGPU canvas.
#[wasm_bindgen]
pub struct Browser {
    pipeline: Pipeline,
    display: Headless,
    report: FrameReport,
    size: (u32, u32),
    scale: f32,
    /// What the page's text field holds: the browser edits it, and [`Doc`] tells the app what was typed.
    typing: Doc,
}

/// What the page's text field must hold, in UTF-16 as a page counts.
#[wasm_bindgen(getter_with_clone)]
pub struct Held {
    /// The text of the focused input; empty where it keeps its own (a terminal).
    pub text: String,
    /// Where the selection starts.
    pub start: usize,
    /// Where it ends.
    pub end: usize,
    /// It is a password: the page's field must not correct or learn it.
    pub secret: bool,
}
/// Mount an ordinary component after the browser grants a compatible device.
pub async fn mount<E: IntoElement>(
    canvas: web_sys::HtmlCanvasElement,
    root: impl FnOnce() -> E + Clone + 'static,
) -> Result<Browser, JsValue> {
    let gpu = GpuRenderer::for_canvas(canvas)
        .await
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
    let pipeline = Pipeline::new(root, false);
    Ok(Browser {
        pipeline,
        display: Headless::new(gpu, Glyphs::for_os(), false),
        report: FrameReport::default(),
        size: (0, 0),
        scale: 1.,
        typing: Doc::new(),
    })
}
impl Browser {
    /// Dispatch logical coordinates against the frame on screen.
    pub fn input(&mut self, input: Input) {
        self.pipeline.input_shown(input, &self.display.shown());
    }

    /// Give the app what the browser typed, as an iPhone's keyboard gives it.
    fn tell_typed(&mut self) {
        let composes = self.pipeline.ime_target().is_none_or(|t| t.composes);
        for event in self.typing.take().into_iter().flat_map(|t| from_typed(t, composes)) {
            let modifiers = Modifiers::default();
            self.input(match event {
                Event::Key { key, text, repeat } => Input::Key(KeyEvent {
                    key,
                    modifiers,
                    repeat,
                    text,
                }),
                Event::KeyUp { key } => Input::KeyUp(KeyEvent {
                    key,
                    modifiers,
                    repeat: false,
                    text: None,
                }),
                Event::Commit(text) => Input::Ime(crate::ImeEvent::Commit(text)),
                Event::Preedit(composed) => Input::Ime(crate::ImeEvent::Preedit(composed)),
                _ => continue,
            });
        }
    }
}
#[wasm_bindgen]
impl Browser {
    /// Whether the current device was removed by the browser.
    pub fn lost(&self) -> bool {
        self.display.web_lost()
    }
    /// Reconfigure the existing canvas and keep component state across device loss.
    pub async fn recover(&mut self) -> Result<(), JsValue> {
        self.display
            .web_recover()
            .await
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        self.size = (0, 0);
        self.display.draw(crate::clock::ticks());
        Ok(())
    }
    /// Resize in physical pixels and apply pending input and component updates.
    pub fn frame(&mut self, width: u32, height: u32, scale: f32) -> Result<(), JsValue> {
        if self.display.web_lost() {
            return Err("WebGPU device lost".into());
        }
        if width == 0 || height == 0 || !scale.is_finite() || scale <= 0. {
            return Ok(());
        }
        let resized = self.size != (width, height) || self.scale != scale;
        if resized {
            self.size = (width, height);
            self.display.web_resize(self.size);
            let (w, h) = (crate::convert::u32_to_f32(width), crate::convert::u32_to_f32(height));
            self.pipeline.told_size((w / scale, h / scale));
        }
        self.scale = scale;
        let mail = self.pipeline.turn(|_| crate::mailbox::deliver()).unwrap_or(false);
        let wake = self.pipeline.idle();
        let shown = self.display.shown();
        let hover = self.pipeline.hover_changed(&shown) && self.pipeline.converge(&shown);
        let at = crate::clock::ticks();
        let due = crate::component::take_due();
        if !(resized || mail || hover || wake.redraw || wake.animating || due) {
            if self.display.web_animating(at) {
                self.display.draw(at);
            }
            return Ok(());
        }
        let begin = self.display.begin(at);
        self.pipeline
            .draw_with(&mut self.display, begin, self.size, self.scale, &mut self.report);
        Ok(())
    }
    /// How the page is looked at, as its media queries tell: with a finger first, with less motion, in the dark; and
    /// whether it shows at all.
    pub fn surroundings(&mut self, touch: bool, reduced: bool, dark: bool, visible: bool) {
        self.pipeline.turn_with(|_, t| {
            crate::environment::set_touch_primary(touch);
            crate::environment::put_reduced_motion(t, reduced);
            crate::environment::put_dark_mode(t, dark);
        });
        self.pipeline.told_visible(visible);
    }
    /// True when a text field has the keyboard.
    pub fn editing(&mut self) -> bool {
        self.pipeline.ime_target().is_some()
    }
    /// Whether the page's text field holds the text of the focused input, so that the browser edits it.
    pub fn mirrors(&self) -> bool {
        self.typing.is_known()
    }
    /// What the page's text field must hold from now on; nothing while it is as it was last told or typed.
    pub fn held(&mut self) -> Option<Held> {
        self.pipeline.ime_target();
        let field: Option<Field> = self.pipeline.typed_into()?.field;
        if !self.typing.differs(field.as_ref()) {
            return None;
        }
        self.typing.follow(field.as_ref());
        let text = field.map_or_else(String::new, |f| f.text);
        let (start, end) = self.typing.selection();
        Some(Held {
            start: to_utf16(&text, start),
            end: to_utf16(&text, end),
            secret: self.pipeline.ime_target().is_some_and(|t| !t.composes),
            text,
        })
    }
    /// The browser made the page's text field hold `text`, its caret at `caret`.
    pub fn became(&mut self, text: &str, caret: usize) {
        self.typing.became(text, from_utf16(text, caret, false));
        self.tell_typed();
    }
    /// The browser selected this much of the page's text field: a caret moved there by the keyboard.
    pub fn selected(&mut self, start: usize, end: usize) {
        let (start, end) = (
            from_utf16(self.typing.text(), start, false),
            from_utf16(self.typing.text(), end, true),
        );
        if (start, end) != self.typing.selection() {
            self.typing.select((start, end));
            self.tell_typed();
        }
    }
    /// Where the caret is, in CSS pixels: left, top, width and height; empty with no text field focused.
    pub fn caret(&mut self) -> Vec<f32> {
        self.pipeline
            .ime_target()
            .map_or_else(Vec::new, |t| vec![t.area.x, t.area.y, t.area.width, t.area.height])
    }
    /// How much of the canvas the on-screen keyboard covers, in CSS pixels.
    pub fn keyboard(&mut self, height: f32) {
        self.pipeline.told_keyboard(height);
    }
    /// Current pointer shape, expressed as a CSS value.
    pub fn cursor(&self) -> String {
        use crate::style::Cursor;
        match self.pipeline.cursor() {
            Cursor::Pointer => "pointer",
            Cursor::Text => "text",
            Cursor::NotAllowed => "not-allowed",
            Cursor::Grab => "grab",
            Cursor::ResizeColumn => "col-resize",
            Cursor::ResizeRow => "row-resize",
            Cursor::ResizeEastWest => "ew-resize",
            Cursor::ResizeNorthSouth => "ns-resize",
            _ => "default",
        }
        .to_owned()
    }
    /// Report uncommitted text without inserting it twice.
    pub fn preedit(&mut self, text: String) {
        self.input(Input::Ime(crate::ImeEvent::Preedit(crate::Preedit {
            cursor: Some((text.len(), text.len())),
            text,
        })));
    }
    /// Preserve the identity of simultaneous contacts.
    pub fn touch(&mut self, id: u32, event: &str, x: f32, y: f32) {
        use crate::TouchPhase;
        let phase = match event {
            "down" => TouchPhase::Started,
            "move" => TouchPhase::Moved,
            "up" => TouchPhase::Ended,
            "cancel" => TouchPhase::Cancelled,
            _ => return,
        };
        self.input(Input::Touch(crate::TouchEvent {
            id: u64::from(id),
            kind: crate::layer::PointerKind::Touch,
            phase,
            x,
            y,
        }));
    }
    /// Map browser pointer events into the shared hit-test pipeline.
    pub fn pointer(&mut self, event: &str, x: f32, y: f32) {
        self.input(match event {
            "down" => Input::MouseDown { x, y },
            "up" => Input::MouseUp { x, y },
            "move" => Input::PointerMoved { x, y },
            "leave" => Input::PointerLeft,
            "blur" => Input::Blur,
            _ => return,
        })
    }
    /// A button other than the first went down, by its number in a browser's pointer event.
    pub fn button(&mut self, number: u16, x: f32, y: f32) {
        let button = match number {
            1 => PointerButton::Middle,
            2 => PointerButton::Secondary,
            other => PointerButton::Other(other),
        };
        self.input(Input::ButtonDown { x, y, button });
    }
    /// Wheel delta in logical pixels.
    pub fn wheel(&mut self, dx: f32, dy: f32) {
        self.input(Input::Wheel { dx, dy })
    }
    /// Supply text for the duration of a browser paste event.
    pub fn paste(&mut self, text: String) {
        self.pipeline
            .act("paste", || crate::clipboard::platform::PASTE.set(Some(text)));
        self.key("v", 2, false, true);
        self.pipeline
            .act("end paste", || crate::clipboard::platform::PASTE.set(None));
    }
    /// Take in what the reader drops on the canvas or pastes; the paths go to
    /// [`Self::dropped`] or [`Self::paste_files`]. It borrows no window: a frame can be drawn meanwhile.
    pub async fn take(files: Vec<web_sys::File>) -> Result<Vec<String>, JsValue> {
        let taken = files::take(files).await.map_err(|e| JsValue::from_str(&e))?;
        Ok(taken.into_iter().map(|p| p.to_string_lossy().into_owned()).collect())
    }
    /// Files are held over the canvas, or no longer.
    pub fn hovered(&mut self, on: bool) {
        self.input(Input::FilesHovered(on));
    }
    /// The files at `paths` were dropped at a place in CSS pixels.
    pub fn dropped(&mut self, x: f32, y: f32, paths: Vec<String>) {
        let paths = paths.into_iter().map(Into::into).collect();
        self.input(Input::FilesDropped { x, y, paths });
    }
    /// Supply files for the duration of a browser paste event.
    pub fn paste_files(&mut self, paths: Vec<String>) {
        let paths = paths.into_iter().map(Into::into).collect();
        self.pipeline
            .act("paste files", || crate::clipboard::platform::FILES.set(Some(paths)));
        self.key("v", 2, false, true);
        self.pipeline
            .act("end paste files", || crate::clipboard::platform::FILES.set(None));
    }
    /// Commit an IME composition.
    pub fn commit(&mut self, text: String) {
        self.input(Input::Ime(crate::ImeEvent::Commit(text)))
    }
    /// Keyboard modifiers are shift, control, alt and meta in bits 0 through 3. Says whether the app did something with
    /// the key, which the browser then must not.
    pub fn key(&mut self, name: &str, flags: u8, repeat: bool, down: bool) -> bool {
        let modifiers = Modifiers {
            shift: flags & 1 != 0,
            control: flags & 2 != 0,
            alt: flags & 4 != 0,
            command: flags & 8 != 0,
        };
        let named = match name {
            "Escape" => Some(NamedKey::Escape),
            "Enter" => Some(NamedKey::Enter),
            "Tab" => Some(NamedKey::Tab),
            " " => Some(NamedKey::Space),
            "ArrowUp" => Some(NamedKey::ArrowUp),
            "ArrowDown" => Some(NamedKey::ArrowDown),
            "ArrowLeft" => Some(NamedKey::ArrowLeft),
            "ArrowRight" => Some(NamedKey::ArrowRight),
            "Home" => Some(NamedKey::Home),
            "End" => Some(NamedKey::End),
            "Delete" => Some(NamedKey::Delete),
            "Backspace" => Some(NamedKey::Backspace),
            "PageDown" => Some(NamedKey::PageDown),
            "PageUp" => Some(NamedKey::PageUp),
            _ => None,
        };
        let key = if let Some(k) = named {
            Key::Named(k)
        } else if name.chars().count() == 1 {
            Key::Character(name.into())
        } else {
            return false;
        };
        let text =
            (down && !modifiers.control && !modifiers.command && name.chars().count() == 1).then(|| name.to_owned());
        let event = KeyEvent {
            key,
            modifiers,
            repeat,
            text,
        };
        let input = if down { Input::Key(event) } else { Input::KeyUp(event) };
        self.pipeline
            .input_shown(input, &self.display.shown())
            .handled_by
            .is_some()
    }
}
impl Drop for Browser {
    fn drop(&mut self) {
        drop(self.pipeline.close());
    }
}
