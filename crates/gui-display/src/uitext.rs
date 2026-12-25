//! The view iOS's keyboard types into ([`crate::typing::TextInput`]): a
//! `UITextInput` over a copy of the app's text ([`Doc`]). winit's own view is
//! a `UIKeyInput` alone, which UIKit gives one delete however long the key is
//! held.
//!
//! It draws nothing and takes no touch. UIKit asks it for text and places in
//! UTF-16 units; the copy counts bytes.

use std::cell::{Cell, OnceCell, RefCell};

use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{DefinedClass as _, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_foundation::{
    NSArray, NSAttributedStringKey, NSComparisonResult, NSDictionary, NSInteger, NSPoint, NSRange, NSRect, NSSize,
    NSString,
};
use objc2_ui_kit::{
    NSWritingDirection, UIKeyInput, UIResponder, UITextAutocapitalizationType, UITextAutocorrectionType, UITextInput,
    UITextInputDelegate, UITextInputStringTokenizer, UITextInputTokenizer, UITextInputTraits, UITextLayoutDirection,
    UITextPosition, UITextRange, UITextSelectionRect, UITextSmartDashesType, UITextSmartInsertDeleteType,
    UITextSmartQuotesType, UITextSpellCheckingType, UITextStorageDirection, UIView,
};

use crate::typing::{Doc, Field, Typed, from_utf16, to_utf16};

/// What the view tells what is typed, with its number.
type On = Box<dyn Fn(u64, Vec<Typed>)>;

/// The view, in the key window until this is dropped. It is beside the app's
/// own view, not in it: UIKit gives the focus a view lets go of to the
/// nearest one around it that takes keys, as winit's does, and the keyboard
/// would stay up for that one.
pub(crate) struct Input {
    view: Retained<View>,
    /// The app's view, whose points a place is in.
    app: Retained<UIView>,
}

impl Input {
    pub(crate) fn new(on: On) -> Option<Self> {
        let mtm = MainThreadMarker::new()?;
        let window = crate::ios::key_window(mtm)?;
        let app = window.rootViewController()?.view()?;
        let view = new_view(mtm, on);
        view.setUserInteractionEnabled(false);
        window.addSubview(&view);
        Some(Self { view, app })
    }

    pub(crate) fn begin(&self) {
        let v = self.view.ivars();
        // What was typed into another input is not the word before this caret.
        let known = v.doc.borrow().is_known();
        if !known {
            self.view.changing(|| *v.doc.borrow_mut() = Doc::new());
        }
        if !self.view.becomeFirstResponder() {
            eprintln!("gui-display: the keyboard's view did not take the focus");
        }
    }

    pub(crate) fn end(&self) {
        self.view.resignFirstResponder();
    }

    pub(crate) fn follow(&self, after: u64, field: Option<&Field>) {
        let v = self.view.ivars();
        // Typed since: another answer comes for that.
        if after != v.told.get() {
            return;
        }
        let differs = v.doc.borrow().differs(field);
        if differs {
            self.view.changing(|| v.doc.borrow_mut().follow(field));
        }
        let secret = field.is_some_and(|f| f.secret);
        if v.secret.replace(secret) != secret {
            self.view.reloadInputViews();
        }
    }

    pub(crate) fn place(&self, [x, y, width, height]: [f64; 4]) {
        let caret = NSRect {
            origin: NSPoint { x, y },
            size: NSSize { width, height },
        };
        let window = self.view.superview();
        self.view
            .setFrame(self.app.convertRect_toView(caret, window.as_deref()));
    }
}

impl Drop for Input {
    fn drop(&mut self) {
        self.view.removeFromSuperview();
    }
}

struct Ivars {
    doc: RefCell<Doc>,
    /// The number of the last thing told.
    told: Cell<u64>,
    on: On,
    secret: Cell<bool>,
    /// UIKit's keyboard, which hears of what it did not do itself.
    delegate: RefCell<Option<Weak<ProtocolObject<dyn UITextInputDelegate>>>>,
    tokenizer: OnceCell<Retained<UITextInputStringTokenizer>>,
}

// ADR-0029 sites 45 to 47: the `unsafe(...)` attributes and the `unsafe impl`s
// of these declarations are objc2's macro syntax, which the `unsafe_code` lint
// does not see. The methods are those of UIKit's headers, whose signatures
// objc2's traits hold and check as the class is made (debug builds).

define_class!(
    /// A place in the text, in UTF-16 units from its start (site 45).
    // SAFETY: UITextPosition is made to be subclassed and asks nothing of a
    // subclass; it has no `Drop`.
    #[unsafe(super(UITextPosition, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = usize]
    #[name = "GuiDisplayTextPosition"]
    struct Position;
);

define_class!(
    /// A range of the text, from one place to another (site 46).
    // SAFETY: UITextRange is made to be subclassed, by one that answers the
    // three methods below; it has no `Drop`.
    #[unsafe(super(UITextRange, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = (usize, usize)]
    #[name = "GuiDisplayTextRange"]
    struct Range;

    impl Range {
        // SAFETY: `@property (readonly, getter=isEmpty) BOOL empty`.
        #[unsafe(method(isEmpty))]
        fn is_empty(&self) -> bool {
            self.ivars().0 == self.ivars().1
        }

        // SAFETY: `@property (readonly) UITextPosition *start`.
        #[unsafe(method_id(start))]
        fn start(&self) -> Retained<UITextPosition> {
            position(self.mtm(), self.ivars().0)
        }

        // SAFETY: `@property (readonly) UITextPosition *end`.
        #[unsafe(method_id(end))]
        fn end(&self) -> Retained<UITextPosition> {
            position(self.mtm(), self.ivars().1)
        }
    }
);

define_class!(
    /// The view (site 47).
    // SAFETY: UIView may be subclassed; the one designated initializer it is
    // made by is `initWithFrame:`, and it has no `Drop`.
    #[unsafe(super(UIView, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Ivars]
    #[name = "GuiDisplayTextInput"]
    struct View;

    impl View {
        // SAFETY: `@property (readonly) BOOL canBecomeFirstResponder`.
        #[unsafe(method(canBecomeFirstResponder))]
        fn can_become_first_responder(&self) -> bool {
            true
        }
    }

    unsafe impl NSObjectProtocol for View {}

    unsafe impl UITextInputTraits for View {
        #[unsafe(method(autocapitalizationType))]
        fn autocapitalization(&self) -> UITextAutocapitalizationType {
            UITextAutocapitalizationType::None
        }

        #[unsafe(method(autocorrectionType))]
        fn autocorrection(&self) -> UITextAutocorrectionType {
            UITextAutocorrectionType::No
        }

        #[unsafe(method(spellCheckingType))]
        fn spell_checking(&self) -> UITextSpellCheckingType {
            UITextSpellCheckingType::No
        }

        #[unsafe(method(smartQuotesType))]
        fn smart_quotes(&self) -> UITextSmartQuotesType {
            UITextSmartQuotesType::No
        }

        #[unsafe(method(smartDashesType))]
        fn smart_dashes(&self) -> UITextSmartDashesType {
            UITextSmartDashesType::No
        }

        #[unsafe(method(smartInsertDeleteType))]
        fn smart_insert_delete(&self) -> UITextSmartInsertDeleteType {
            UITextSmartInsertDeleteType::No
        }

        #[unsafe(method(isSecureTextEntry))]
        fn is_secure(&self) -> bool {
            self.ivars().secret.get()
        }
    }

    unsafe impl UIKeyInput for View {
        // Always: an app acts on delete in an empty input too.
        #[unsafe(method(hasText))]
        fn has_text(&self) -> bool {
            true
        }

        #[unsafe(method(insertText:))]
        fn insert_text(&self, text: &NSString) {
            self.edit(|doc| doc.insert(&text.to_string()));
        }

        #[unsafe(method(deleteBackward))]
        fn delete_backward(&self) {
            let known = self.ivars().doc.borrow().is_known();
            if known {
                self.edit(Doc::delete);
            } else {
                // One blank for another: told of, or the held key stops.
                self.changing(|| self.edit(Doc::delete));
            }
        }
    }

    unsafe impl UITextInput for View {
        #[unsafe(method_id(textInRange:))]
        fn text_in(&self, range: &UITextRange) -> Option<Retained<NSString>> {
            let doc = self.ivars().doc.borrow();
            let (from, to) = bytes(doc.text(), range);
            doc.text().get(from..to).map(NSString::from_str)
        }

        #[unsafe(method(replaceRange:withText:))]
        fn replace(&self, range: &UITextRange, text: &NSString) {
            self.edit(|doc| doc.replace(bytes(doc.text(), range), &text.to_string()));
        }

        #[unsafe(method_id(selectedTextRange))]
        fn selected(&self) -> Option<Retained<UITextRange>> {
            let doc = self.ivars().doc.borrow();
            Some(range(self.mtm(), doc.text(), doc.selection()))
        }

        #[unsafe(method(setSelectedTextRange:))]
        fn select(&self, range: Option<&UITextRange>) {
            if let Some(range) = range {
                self.edit(|doc| doc.select(bytes(doc.text(), range)));
            }
        }

        #[unsafe(method_id(markedTextRange))]
        fn marked(&self) -> Option<Retained<UITextRange>> {
            let doc = self.ivars().doc.borrow();
            doc.marked().map(|m| range(self.mtm(), doc.text(), m))
        }

        #[unsafe(method_id(markedTextStyle))]
        fn marked_style(&self) -> Option<Retained<NSDictionary<NSAttributedStringKey, AnyObject>>> {
            None
        }

        // The app draws what is composed in its own way.
        #[unsafe(method(setMarkedTextStyle:))]
        fn set_marked_style(&self, _style: Option<&NSDictionary<NSAttributedStringKey, AnyObject>>) {}

        #[unsafe(method(setMarkedText:selectedRange:))]
        fn compose(&self, text: Option<&NSString>, selected: NSRange) {
            let text = text.map(NSString::to_string).unwrap_or_default();
            let end = selected.location.saturating_add(selected.length);
            let caret = (from_utf16(&text, selected.location, false), from_utf16(&text, end, true));
            self.edit(|doc| doc.compose(&text, caret));
        }

        #[unsafe(method(unmarkText))]
        fn unmark(&self) {
            self.edit(Doc::commit);
        }

        #[unsafe(method_id(beginningOfDocument))]
        fn beginning(&self) -> Retained<UITextPosition> {
            position(self.mtm(), 0)
        }

        #[unsafe(method_id(endOfDocument))]
        fn end_of_document(&self) -> Retained<UITextPosition> {
            position(self.mtm(), self.length())
        }

        #[unsafe(method_id(textRangeFromPosition:toPosition:))]
        fn range_between(&self, from: &UITextPosition, to: &UITextPosition) -> Option<Retained<UITextRange>> {
            Some(new_range(self.mtm(), (at(from), at(to))))
        }

        #[unsafe(method_id(positionFromPosition:offset:))]
        fn moved(&self, from: &UITextPosition, by: NSInteger) -> Option<Retained<UITextPosition>> {
            self.step(from, by)
        }

        #[unsafe(method_id(positionFromPosition:inDirection:offset:))]
        fn moved_in(
            &self,
            from: &UITextPosition,
            direction: UITextLayoutDirection,
            by: NSInteger,
        ) -> Option<Retained<UITextPosition>> {
            let back = is_back(direction);
            self.step(from, if back { by.saturating_neg() } else { by })
        }

        #[unsafe(method(comparePosition:toPosition:))]
        fn compare(&self, a: &UITextPosition, b: &UITextPosition) -> NSComparisonResult {
            at(a).cmp(&at(b)).into()
        }

        #[unsafe(method(offsetFromPosition:toPosition:))]
        fn offset(&self, from: &UITextPosition, to: &UITextPosition) -> NSInteger {
            let signed = |at: usize| NSInteger::try_from(at).unwrap_or(NSInteger::MAX);
            signed(at(to)).saturating_sub(signed(at(from)))
        }

        #[unsafe(method_id(inputDelegate))]
        fn delegate(&self) -> Option<Retained<ProtocolObject<dyn UITextInputDelegate>>> {
            self.keyboard()
        }

        #[unsafe(method(setInputDelegate:))]
        fn set_delegate(&self, delegate: Option<&ProtocolObject<dyn UITextInputDelegate>>) {
            *self.ivars().delegate.borrow_mut() = delegate.map(Weak::new);
        }

        #[unsafe(method_id(tokenizer))]
        fn tokenizer(&self) -> Retained<ProtocolObject<dyn UITextInputTokenizer>> {
            let tokenizer = self.ivars().tokenizer.get_or_init(|| new_tokenizer(self));
            ProtocolObject::from_retained(tokenizer.clone())
        }

        #[unsafe(method_id(positionWithinRange:farthestInDirection:))]
        fn farthest(&self, range: &UITextRange, direction: UITextLayoutDirection) -> Option<Retained<UITextPosition>> {
            Some(if is_back(direction) { range.start() } else { range.end() })
        }

        #[unsafe(method_id(characterRangeByExtendingPosition:inDirection:))]
        fn extended(&self, from: &UITextPosition, direction: UITextLayoutDirection) -> Option<Retained<UITextRange>> {
            let to = self.step(from, if is_back(direction) { -1 } else { 1 });
            to.map(|to| new_range(self.mtm(), (at(from), at(&to))))
        }

        #[unsafe(method(baseWritingDirectionForPosition:inDirection:))]
        fn writing_direction(&self, _at: &UITextPosition, _direction: UITextStorageDirection) -> NSWritingDirection {
            NSWritingDirection::Natural
        }

        #[unsafe(method(setBaseWritingDirection:forRange:))]
        fn set_writing_direction(&self, _direction: NSWritingDirection, _range: &UITextRange) {}

        // The view is where the caret is: any place asked of is there.
        #[unsafe(method(firstRectForRange:))]
        fn first_rect(&self, _range: &UITextRange) -> NSRect {
            self.bounds()
        }

        #[unsafe(method(caretRectForPosition:))]
        fn caret_rect(&self, _at: &UITextPosition) -> NSRect {
            self.bounds()
        }

        #[unsafe(method_id(selectionRectsForRange:))]
        fn selection_rects(&self, _range: &UITextRange) -> Retained<NSArray<UITextSelectionRect>> {
            NSArray::new()
        }

        #[unsafe(method_id(closestPositionToPoint:))]
        fn closest(&self, _point: NSPoint) -> Option<Retained<UITextPosition>> {
            let doc = self.ivars().doc.borrow();
            Some(position(self.mtm(), to_utf16(doc.text(), doc.selection().1)))
        }

        #[unsafe(method_id(closestPositionToPoint:withinRange:))]
        fn closest_in(&self, _point: NSPoint, range: &UITextRange) -> Option<Retained<UITextPosition>> {
            Some(range.end())
        }

        #[unsafe(method_id(characterRangeAtPoint:))]
        fn character_at(&self, _point: NSPoint) -> Option<Retained<UITextRange>> {
            None
        }
    }
);

impl View {
    /// Do `edit` to the copy, and tell what it stands for.
    fn edit(&self, edit: impl FnOnce(&mut Doc)) {
        let v = self.ivars();
        let typed = {
            let mut doc = v.doc.borrow_mut();
            edit(&mut doc);
            doc.take()
        };
        if typed.is_empty() {
            return;
        }
        let number = v.told.get().wrapping_add(1);
        v.told.set(number);
        (v.on)(number, typed);
    }

    /// UIKit's keyboard, while it listens.
    fn keyboard(&self) -> Option<Retained<ProtocolObject<dyn UITextInputDelegate>>> {
        self.ivars().delegate.borrow().as_ref().and_then(Weak::load)
    }

    /// Change the copy by `change`, which the keyboard did not ask for: it is
    /// told before and after, and reads the text again.
    fn changing<R>(&self, change: impl FnOnce() -> R) -> R {
        let delegate = self.keyboard();
        let this: &ProtocolObject<dyn UITextInput> = ProtocolObject::from_ref(self);
        if let Some(d) = &delegate {
            d.selectionWillChange(Some(this));
            d.textWillChange(Some(this));
        }
        let done = change();
        if let Some(d) = &delegate {
            d.textDidChange(Some(this));
            d.selectionDidChange(Some(this));
        }
        done
    }

    fn length(&self) -> usize {
        let doc = self.ivars().doc.borrow();
        to_utf16(doc.text(), doc.text().len())
    }

    /// `by` units from `from`, on to the edge of the character that is in;
    /// `None` past either end.
    fn step(&self, from: &UITextPosition, by: NSInteger) -> Option<Retained<UITextPosition>> {
        let to = at(from).checked_add_signed(by).filter(|to| *to <= self.length())?;
        let doc = self.ivars().doc.borrow();
        let byte = from_utf16(doc.text(), to, by > 0);
        Some(position(self.mtm(), to_utf16(doc.text(), byte)))
    }
}

fn is_back(direction: UITextLayoutDirection) -> bool {
    matches!(direction, UITextLayoutDirection::Left | UITextLayoutDirection::Up)
}

/// The UTF-16 offset of `position`, one of ours.
fn at(position: &UITextPosition) -> usize {
    position.downcast_ref::<Position>().map_or(0, |p| *p.ivars())
}

/// The bytes of `text` that `range` is of.
fn bytes(text: &str, range: &UITextRange) -> (usize, usize) {
    let (from, to) = (at(&range.start()), at(&range.end()));
    (from_utf16(text, from, false), from_utf16(text, to, true))
}

/// The range of `bytes` of `text`.
fn range(mtm: MainThreadMarker, text: &str, bytes: (usize, usize)) -> Retained<UITextRange> {
    new_range(mtm, (to_utf16(text, bytes.0), to_utf16(text, bytes.1)))
}

#[expect(unsafe_code, reason = "initializes a text position (ADR-0029, site 48)")]
fn position(mtm: MainThreadMarker, at: usize) -> Retained<UITextPosition> {
    let this = mtm.alloc::<Position>().set_ivars(at);
    // SAFETY: `-[UITextPosition init]` takes nothing and returns the object.
    let this: Retained<Position> = unsafe { msg_send![super(this), init] };
    this.into_super()
}

/// A range between two places, whichever comes first.
#[expect(unsafe_code, reason = "initializes a text range (ADR-0029, site 49)")]
fn new_range(mtm: MainThreadMarker, (a, b): (usize, usize)) -> Retained<UITextRange> {
    let this = mtm.alloc::<Range>().set_ivars((a.min(b), a.max(b)));
    // SAFETY: `-[UITextRange init]` takes nothing and returns the object.
    let this: Retained<Range> = unsafe { msg_send![super(this), init] };
    this.into_super()
}

#[expect(unsafe_code, reason = "initializes the keyboard's view (ADR-0029, site 50)")]
fn new_view(mtm: MainThreadMarker, on: On) -> Retained<View> {
    let this = mtm.alloc::<View>().set_ivars(Ivars {
        doc: RefCell::new(Doc::new()),
        told: Cell::new(0),
        on,
        secret: Cell::new(false),
        delegate: RefCell::new(None),
        tokenizer: OnceCell::new(),
    });
    // SAFETY: `-[UIView initWithFrame:]` takes a `CGRect` and returns the view.
    unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] }
}

#[expect(unsafe_code, reason = "initializes the view's tokenizer (ADR-0029, site 51)")]
fn new_tokenizer(view: &View) -> Retained<UITextInputStringTokenizer> {
    let this = view.mtm().alloc();
    // SAFETY: the view is a responder that conforms to `UITextInput`. The
    // tokenizer keeps it weakly, and the view owns the tokenizer.
    unsafe { UITextInputStringTokenizer::initWithTextInput(this, view) }
}
