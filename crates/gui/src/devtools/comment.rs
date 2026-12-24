//! Point and comment: the person at a live window says what is wrong with
//! what they see, and an agent reads it with the node it is about.
//!
//! Shift+F12 turns it on in a window that answers devtools commands. The
//! node under the pointer is outlined; a click picks it and takes the frame
//! as it was then; what is typed goes in a box beside it, Enter sends it and
//! Esc drops it. `comments` answers with those sent.
//!
//! The box is drawn over the frame, as the debug overlay is, and is no part
//! of the app's tree: the app gets none of the input meanwhile, so its focus
//! stays where it was and an open menu stays open to be commented on.

use std::path::PathBuf;

use super::{Local, SIGHT, clicked_for, label, node_detail, save, shown_rect};
use crate::compositor::Presented;
use crate::edit::TextEdit;
use crate::events::{ImeEvent, Key, KeyEvent, NamedKey};
use crate::focus::FocusHandle;
use crate::geometry::Bounds;
use crate::image::Pixels;
use crate::interact::{self, ImeTarget};
use crate::layout::{Content, Frame, FrameNode};
use crate::overlay::CommentView;
use crate::window::Input;

/// The comments made on one window, and the one being made.
#[derive(Default)]
pub(crate) struct Comments {
    on: bool,
    /// Where the pointer is, `None` outside the window.
    pointer: Option<(f32, f32)>,
    /// Where the app was last told the pointer is differs from
    /// [`Self::pointer`]: it moved while the app was not told.
    moved: bool,
    /// The node under it, outlined until one is picked.
    under: Option<(Bounds, String)>,
    draft: Option<Draft>,
    sent: Vec<Comment>,
    /// The app's handle, told of each as it is sent.
    to: Option<Local>,
    /// What is drawn over the frame is out of date.
    changed: bool,
    /// The size of the frame it was drawn over, physical pixels.
    size: (u32, u32),
}

/// A comment being typed.
struct Draft {
    text: TextEdit,
    /// The node it is about, where the screen showed it.
    bounds: Bounds,
    label: String,
    /// What the devtools say of the node, and of those it sits in.
    about: String,
    shot: Shot,
    /// Who the input method types into: a new one for each comment, so a
    /// composition never carries over to the next.
    field: FocusHandle,
    /// Where its box is drawn, once it was.
    area: Option<Bounds>,
}

/// The frame as it was when its node was picked.
enum Shot {
    /// To be read back once the renderer can be asked.
    Due,
    Taken(Pixels),
    Failed,
}

/// What the person at a window said of a node in it. Its `Display` is what
/// `comments` answers for it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Comment {
    /// Which it is of those made on the window, from 1.
    pub number: usize,
    /// What was typed.
    pub text: String,
    /// The node, those it sits in, and where the screenshot is, in lines.
    pub about: String,
    /// The frame as the node was picked, with it outlined (a PNG); `None`
    /// when it could not be read back or written.
    pub screenshot: Option<PathBuf>,
}

/// What a window does with an input after [`Comments::input`].
#[derive(Debug, PartialEq)]
pub(crate) enum Taken {
    /// It is the app's.
    No,
    /// It went to the comments.
    Yes,
    /// It turned them off: the app is told where the pointer went meanwhile.
    Off(Option<Input>),
}

impl Comments {
    /// Tell the app of each comment through its handle.
    pub(crate) fn tell(&mut self, to: Local) {
        self.to = Some(to);
    }

    /// Whether they are on: the app is given no pointer or key.
    pub(crate) fn on(&self) -> bool {
        self.on
    }

    /// Whether `input` turns them on or off.
    pub(crate) fn toggles(input: &Input) -> bool {
        matches!(input, Input::Key(ev) if !ev.repeat && ev.is(NamedKey::F12) && ev.modifiers.shift)
    }

    /// Take `input`, which came while `seen` was on screen over `frame`.
    /// What ends something the app was told of (a release, the window's
    /// focus lost) is the app's still.
    pub(crate) fn input(&mut self, input: &Input, frame: &Frame, seen: &Presented) -> Taken {
        if Self::toggles(input) {
            return if self.on { self.off() } else { self.start(frame, seen) };
        }
        if !self.on {
            return Taken::No;
        }
        match input {
            Input::PointerMoved { x, y } => {
                (self.pointer, self.moved) = (Some((*x, *y)), true);
                self.look(frame, seen);
            }
            Input::PointerLeft => {
                (self.pointer, self.moved) = (None, true);
                self.look(frame, seen);
            }
            Input::MouseDown { x, y } => self.pick(frame, seen, (*x, *y)),
            Input::Key(ev) => return self.key(ev),
            Input::Ime(ev) => {
                if let Some(d) = &mut self.draft {
                    match ev {
                        ImeEvent::Preedit(p) => d.text.compose(p.clone()),
                        ImeEvent::Commit(s) => d.text.commit(s),
                    }
                    self.changed = true;
                }
            }
            Input::ButtonDown { .. } | Input::Touch(_) => {}
            // The app's: a release of what it saw pressed, what it holds,
            // and what comes from no hand at the window.
            Input::MouseUp { .. }
            | Input::KeyUp(_)
            | Input::Modifiers(_)
            | Input::Blur
            | Input::Wheel { .. }
            | Input::WheelAt { .. }
            | Input::FilesHovered(_)
            | Input::FilesDropped { .. }
            | Input::Act(_) => return Taken::No,
        }
        Taken::Yes
    }

    fn start(&mut self, frame: &Frame, seen: &Presented) -> Taken {
        (self.on, self.moved, self.changed) = (true, false, true);
        self.look(frame, seen);
        Taken::Yes
    }

    fn off(&mut self) -> Taken {
        (self.on, self.changed) = (false, true);
        (self.draft, self.under) = (None, None);
        Taken::Off(self.moved.then_some(match self.pointer {
            Some((x, y)) => Input::PointerMoved { x, y },
            None => Input::PointerLeft,
        }))
    }

    /// Where the app says the pointer is, told as input goes to it: the node
    /// under it is outlined as soon as the comments are on.
    pub(crate) fn follow(&mut self, input: &Input) {
        match input {
            Input::PointerMoved { x, y } => self.pointer = Some((*x, *y)),
            Input::PointerLeft => self.pointer = None,
            _ => {}
        }
    }

    /// Outline what is under the pointer.
    fn look(&mut self, frame: &Frame, seen: &Presented) {
        let under = self.pointer.and_then(|p| pointed(frame, seen, p)).map(|i| {
            let rect = rect_of(frame, seen, i);
            (rect, label(frame, i))
        });
        if self.under != under {
            self.under = under;
            self.changed = true;
        }
    }

    /// Pick the node at `point`; the text of a comment not sent goes on to it.
    fn pick(&mut self, frame: &Frame, seen: &Presented, point: (f32, f32)) {
        let Some(i) = pointed(frame, seen, point) else { return };
        let (x, y) = point;
        let window = frame.viewport(SIGHT);
        let ancestry = frame
            .ancestors(i)
            .skip(1)
            .map(|a| format!("  in {}\n", label(frame, a)))
            .collect::<String>();
        let takes = clicked_for(frame, i).map_or("nothing".to_owned(), |c| label(frame, c));
        self.draft = Some(Draft {
            text: self.draft.take().map(|d| d.text).unwrap_or_default(),
            bounds: rect_of(frame, seen, i),
            label: label(frame, i),
            about: format!(
                "pointed at ({x:.0},{y:.0}) in a {:.0}x{:.0} window\n{}\n{ancestry}what takes a click there: {takes}",
                window.width,
                window.height,
                node_detail(frame, i).trim_end(),
            ),
            shot: Shot::Due,
            field: FocusHandle::new(),
            area: None,
        });
        (self.under, self.changed) = (None, true);
    }

    fn key(&mut self, ev: &KeyEvent) -> Taken {
        self.changed = true;
        let Some(d) = &mut self.draft else {
            return if ev.is(NamedKey::Escape) {
                self.off()
            } else {
                Taken::Yes
            };
        };
        match &ev.key {
            Key::Named(NamedKey::Escape) => self.draft = None,
            Key::Named(NamedKey::Enter) if ev.modifiers.shift || ev.modifiers.alt => d.text.insert("\n"),
            Key::Named(NamedKey::Enter) => self.send(),
            Key::Named(NamedKey::Backspace) => {
                let to = back(d.text.text(), ev);
                d.text.delete_to(to);
            }
            _ => match interact::undoes(ev) {
                Some(true) => drop(d.text.redo()),
                Some(false) => drop(d.text.undo()),
                None => {
                    if let Some(s) = interact::typed(ev) {
                        d.text.insert(s);
                    }
                }
            },
        }
        Taken::Yes
    }

    /// Send the comment being typed, once it says something.
    fn send(&mut self) {
        let said = |d: &Draft| !d.text.text().trim().is_empty();
        let Some(d) = self.draft.take_if(|d| said(d)) else {
            return;
        };
        let number = self.sent.len().saturating_add(1);
        let (shot, screenshot) = match &d.shot {
            Shot::Taken(p) => {
                let path = shots_dir().join(format!("{number}.png"));
                match save(p, &path) {
                    Ok(()) => (
                        format!("screenshot {} (the node is outlined)", path.display()),
                        Some(path),
                    ),
                    Err(e) => (format!("screenshot not written to {}: {e}", path.display()), None),
                }
            }
            Shot::Due | Shot::Failed => ("no screenshot: the frame could not be read back".to_owned(), None),
        };
        let comment = Comment {
            number,
            text: d.text.text().trim().to_owned(),
            about: format!("{}\n{shot}", d.about),
            screenshot,
        };
        // Whoever started the app hears of it with nothing asked.
        eprintln!("devtools: {comment}\n");
        if let Some(to) = &self.to {
            to.commented(comment.clone());
        }
        self.sent.push(comment);
    }

    /// The node picked and not yet in a screenshot: the frame is read back
    /// with it outlined.
    pub(crate) fn wants_shot(&self) -> Option<Bounds> {
        let d = self.draft.as_ref()?;
        matches!(d.shot, Shot::Due).then_some(d.bounds)
    }

    /// The frame read back for [`Self::wants_shot`].
    pub(crate) fn shot(&mut self, pixels: Option<Pixels>) {
        if let Some(d) = &mut self.draft {
            d.shot = pixels.map_or(Shot::Failed, Shot::Taken);
        }
    }

    /// A frame of `size` was drawn: what is over it is drawn again for
    /// another size.
    pub(crate) fn drawn(&mut self, size: (u32, u32)) {
        self.changed |= self.on && self.size != size;
        self.size = size;
    }

    /// Whether to draw over the frame again: `Some(None)` clears it.
    pub(crate) fn redraw(&mut self) -> Option<Option<CommentView>> {
        if !std::mem::take(&mut self.changed) {
            return None;
        }
        Some(self.on.then(|| CommentView {
            sent: self.sent.len(),
            node: match &self.draft {
                Some(d) => Some((d.bounds, d.label.clone())),
                None => self.under.clone(),
            },
            typed: self.draft.as_ref().map(|d| {
                let (shown, _) = d.text.composed(None);
                shown.text.to_string()
            }),
        }))
    }

    /// Where the box was drawn.
    pub(crate) fn placed(&mut self, area: Option<Bounds>) {
        if let Some(d) = &mut self.draft {
            d.area = area;
        }
    }

    /// Where an input method types while a comment is typed.
    pub(crate) fn ime_target(&self) -> Option<ImeTarget> {
        let d = self.draft.as_ref()?;
        Some(ImeTarget {
            field: d.field.id(),
            area: d.area?,
            composes: true,
            run: 0,
        })
    }

    /// `comments`: those sent after number `after`.
    pub(super) fn told(&self, after: usize) -> String {
        let new: Vec<String> = self
            .sent
            .iter()
            .filter(|c| c.number > after)
            .map(ToString::to_string)
            .collect();
        if new.is_empty() {
            return format!(
                "no comment after {after} ({} sent; Shift+F12 in the window starts one)",
                self.sent.len()
            );
        }
        new.join("\n\n")
    }
}

impl std::fmt::Display for Comment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "comment {}: {}\n{}", self.number, self.text, self.about)
    }
}

/// Where this process's screenshots of comments go.
fn shots_dir() -> PathBuf {
    std::env::temp_dir().join(format!("gui-comments-{}", std::process::id()))
}

/// Node `i` where the screen shows it, cut to what its scroll containers show.
fn rect_of(frame: &Frame, seen: &Presented, i: usize) -> Bounds {
    let Some(n) = frame.node(i) else {
        return Bounds::default();
    };
    let rect = shown_rect(frame, Some(seen), i, n.bounds(SIGHT));
    frame.window_clip(n).map_or(rect, |c| rect.intersect(&c))
}

/// Whether node `n` shows anything of its own: a box that only places its
/// children is not what a person points at.
fn paints(n: &FrameNode) -> bool {
    let l = &n.look;
    !matches!(n.content, Content::None)
        || l.background.is_some()
        || l.border_color.is_some()
        || l.ring.is_some()
        || !l.shadows.is_empty()
}

/// The node a person points at: the one a click there reaches, and in it the
/// last painted of those under the point that show something. (A click goes
/// past a text to the button it sits in; a comment is about the text.)
fn pointed(frame: &Frame, seen: &Presented, (x, y): (f32, f32)) -> Option<usize> {
    let hit = interact::hit_presented(frame, Some(seen), x, y);
    let within = |i: usize| hit.is_none_or(|h| frame.ancestors(i).any(|a| a == h));
    frame
        .entries()
        .filter(|(_, n)| !n.look.invisible && paints(n))
        .map(|(i, _)| i)
        .filter(|&i| rect_of(frame, seen, i).contains(x, y) && within(i))
        .last()
        .or(hit)
}

/// Where Backspace reaches from the end of `text`: a letter as it is read,
/// with Option (Control elsewhere) a word, with Command all of the line.
fn back(text: &str, ev: &KeyEvent) -> usize {
    let word = if cfg!(target_os = "macos") {
        ev.modifiers.alt
    } else {
        ev.modifiers.control
    };
    if cfg!(target_os = "macos") && ev.modifiers.command {
        return text.rfind('\n').map_or(0, |i| i.saturating_add(1));
    }
    if word {
        let end = text.trim_end().len();
        let words = text.get(..end).unwrap_or_default();
        return words
            .char_indices()
            .rev()
            .find(|(_, c)| c.is_whitespace())
            .map_or(0, |(i, c)| i.saturating_add(c.len_utf8()));
    }
    icu_segmenter::GraphemeClusterSegmenter::new()
        .segment_str(text)
        .filter(|&i| i < text.len())
        .last()
        .unwrap_or(0)
}
