//! The list of `unsafe` sites of the boundary crate, pinned (ADR-0029), and
//! the macOS versions of what the macOS backend calls.
//!
//! The lints make each site documented and single; this makes adding one a
//! visible change: the count below has to be edited, and the ADR's rule is
//! that such a change is reviewed by a second model family before it lands.

/// Each source file, its text, and how many `unsafe` blocks and `unsafe`
/// declarations (extern blocks, impls, functions) it may hold. Each of them
/// is lifted by one `#[expect(unsafe_code, …)]` on its own function or
/// extern block, so the count of those is the sum.
const SITES: [(&str, &str, usize, usize); 24] = [
    ("metal.rs", include_str!("../src/metal.rs"), 8, 0),
    ("lib.rs", include_str!("../src/lib.rs"), 0, 0),
    ("app.rs", include_str!("../src/app.rs"), 0, 0),
    // Site 21: the thread_selfcounts declaration.
    ("counts.rs", include_str!("../src/counts.rs"), 0, 1),
    ("ticks.rs", include_str!("../src/ticks.rs"), 0, 0),
    ("gamut.rs", include_str!("../src/gamut.rs"), 0, 0),
    ("edid.rs", include_str!("../src/edid.rs"), 0, 0),
    ("scroll.rs", include_str!("../src/scroll.rs"), 0, 0),
    ("keyboard.rs", include_str!("../src/keyboard.rs"), 0, 0),
    ("loupe.rs", include_str!("../src/loupe.rs"), 0, 0),
    // Sites 29–33: the notification a keyboard block is handed, UIKit's keyboard notification name and frame key,
    // and the observer's registration and removal. (Site 34 is retired: `NSValue::get_rect` unboxes the frame
    // safely, checking the boxed type.) Site 56: a trait collection's light or dark.
    ("ios.rs", include_str!("../src/ios.rs"), 6, 0),
    // Site 35: AppKit's PNG encoder for a TIFF-only clipboard image, called with an empty property dictionary.
    ("pasteboard.rs", include_str!("../src/pasteboard.rs"), 1, 0),
    // Site 36: iOS's URL opening, called with an empty options dictionary and no completion handler.
    ("open.rs", include_str!("../src/open.rs"), 1, 0),
    // Sites 40–43: a chosen photo's file loaded, the URL and error its block is handed, and a chooser's delegate set.
    // (Sites 39 and 44, the PhotosUI declarations and the delegate class, are objc2's macro syntax, which the lint
    // does not see.)
    ("pick.rs", include_str!("../src/pick.rs"), 4, 0),
    // Sites 37 and 38: a surface texture's Metal drawable, and its presented handler (D488).
    ("presented.rs", include_str!("../src/presented.rs"), 2, 0),
    // Sites 1–9 and 12–19, the ColorSync declaration, the Mach clock declaration (20), the two application
    // activity notification names (22, 23), the reopen handler's registration (25), the title-bar strip's
    // `mouseDownCanMoveWindow` added to winit's view class (26), the title bar a window button sits in (27) and the
    // title-bar action queued on the main operation queue (28). Site 24, the reopen handler's class, is objc2's
    // `define_class!` syntax, which the lint does not see.
    ("macos.rs", include_str!("../src/macos.rs"), 23, 2),
    // Sites 52 to 54: a share picker (macOS) and a share sheet (iOS) made for a string, and a dragged item's picture.
    // (Site 55, the drag's source, is `define_class!` syntax: `CLASS_PROTOCOLS`.)
    ("services.rs", include_str!("../src/services.rs"), 3, 0),
    ("speech.rs", include_str!("../src/speech.rs"), 0, 0),
    ("recognizer.rs", include_str!("../src/recognizer.rs"), 0, 0),
    // Sites 63 to 116: a speech session's calls (permissions, recognizer, request, task, engine, tap, a buffer's
    // samples, and on iOS the audio session), one each.
    ("listener.rs", include_str!("../src/listener.rs"), 54, 0),
    // Sites 57 to 62: three methods of winit's view class wrapped, winit's own called from the wrappers, and its
    // `setMarkedText:` and `markedRange`.
    ("system_text.rs", include_str!("../src/system_text.rs"), 6, 0),
    ("typing.rs", include_str!("../src/typing.rs"), 0, 0),
    // Sites 48 to 51: a text position, a text range, the keyboard's view and its tokenizer made. (Sites 45 to 47,
    // the three classes, are objc2's `define_class!` syntax, which the lint does not see: `CLASS_PROTOCOLS`.)
    ("uitext.rs", include_str!("../src/uitext.rs"), 4, 0),
    // Xlib's XCB connection, and adopting it (ADR-0029's table, 10 and 11).
    ("x11.rs", include_str!("../src/x11.rs"), 2, 0),
];

/// The `unsafe impl`s of a file that say, inside `define_class!`, which
/// protocols a class answers: the macro's syntax, which takes no `#[expect]`.
/// ADR-0029's table has the class.
const CLASS_PROTOCOLS: [(&str, usize); 2] = [("uitext.rs", 4), ("services.rs", 2)];

/// The code of a line: what comes before a `//` comment, with what string
/// literals hold blanked (a string may name a function it does not call).
fn code(line: &str) -> String {
    let line = line.split("//").next().unwrap_or(line);
    let mut out = String::with_capacity(line.len());
    let mut quoted = false;
    for c in line.chars() {
        if c == '"' {
            quoted = !quoted;
            out.push(c);
        } else if !quoted {
            out.push(c);
        }
    }
    out
}

/// The text of a file before its tests.
fn shipped(text: &str) -> &str {
    text.split("#[cfg(test)]\nmod tests").next().unwrap_or(text)
}

#[test]
fn the_unsafe_sites_are_the_ones_listed() {
    for (file, text, blocks, declarations) in SITES {
        let found_blocks = text.lines().map(code).filter(|l| l.contains("unsafe {")).count();
        let found_declarations = text
            .lines()
            .map(code)
            .filter(|l| {
                ["unsafe extern", "unsafe impl", "unsafe fn", "unsafe trait"]
                    .iter()
                    .any(|d| l.contains(d))
            })
            .count();
        assert_eq!(
            found_blocks, blocks,
            "{file}: unsafe blocks; a new site needs ADR-0029's review"
        );
        let protocols = CLASS_PROTOCOLS.iter().find(|(f, _)| *f == file).map_or(0, |(_, n)| *n);
        assert_eq!(
            found_declarations,
            declarations + protocols,
            "{file}: unsafe declarations"
        );
    }
}

#[test]
fn every_lift_is_one_expect_on_one_function_or_extern_block() {
    for (file, text, blocks, declarations) in SITES {
        let lines: Vec<String> = text.lines().map(code).collect();
        let lifts: Vec<usize> = (0..lines.len()).filter(|i| lines[*i].contains("unsafe_code")).collect();
        assert_eq!(
            lifts.len(),
            blocks + declarations,
            "{file}: one `#[expect(unsafe_code, …)]` per site, no more"
        );
        for i in lifts {
            let line = lines[i].trim();
            let previous = lines[..i].iter().rev().map(|l| l.trim()).find(|l| !l.is_empty());
            // `#[expect(unsafe_code, …)]` on one line, or rustfmt's
            // `#[expect(` then `unsafe_code,` on the next.
            let attribute = if line.starts_with("#[expect(unsafe_code") {
                true
            } else {
                line == "unsafe_code," && previous == Some("#[expect(")
            };
            assert!(
                attribute,
                "{file}:{}: `unsafe_code` lifted other than by an outer `#[expect]` (a module or crate lift, an `allow`, a `cfg_attr`)",
                i + 1
            );
            // The item it is on: past the attribute's own lines and any
            // other attribute, a function or an extern block, nothing wider.
            let item = lines[i + 1..]
                .iter()
                .map(|l| l.trim())
                .find(|l| {
                    !(l.is_empty()
                        || l.starts_with("#[")
                        || l.starts_with(")]")
                        || l.starts_with("reason")
                        || l.starts_with('"')
                        || l.ends_with(',') && !l.contains('('))
                })
                .unwrap_or("");
            let item = item
                .strip_prefix("pub(crate) ")
                .or(item.strip_prefix("pub "))
                .unwrap_or(item);
            assert!(
                item.starts_with("fn ") || item.starts_with("unsafe extern"),
                "{file}:{}: `unsafe_code` lifted on `{item}`, not on one function",
                i + 1
            );
        }
    }
}

#[test]
fn the_crate_denies_unsafe_code_by_default() {
    let manifest = include_str!("../Cargo.toml");
    assert!(manifest.lines().any(|l| l.trim() == "unsafe_code = \"deny\""));
    for (file, text, ..) in SITES {
        assert!(
            !text.lines().map(code).any(|l| l.contains("#![")),
            "{file}: a module or crate attribute could lift a lint for all of it"
        );
    }
}

#[test]
fn every_source_file_is_listed() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut on_disk: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    on_disk.sort();
    let mut listed: Vec<String> = SITES.iter().map(|s| s.0.to_owned()).collect();
    listed.sort();
    assert_eq!(on_disk, listed, "a source file the site list does not count");
}

#[test]
fn every_site_is_a_function_of_its_own_with_its_reason() {
    for (file, text, ..) in SITES {
        let lines: Vec<&str> = text.lines().collect();
        for (i, line) in lines.iter().enumerate() {
            if !code(line).contains("unsafe {") {
                continue;
            }
            // Walk up to the function's attributes: an `#[expect(unsafe_code, …)]`
            // (its lint on the attribute's line or the next, as rustfmt
            // breaks it) must come before another `unsafe {` does.
            let lifted = lines[..i]
                .iter()
                .rev()
                .map(|l| code(l).trim().to_owned())
                .take_while(|l| !l.contains("unsafe {"))
                .any(|l| l.starts_with("#[expect(unsafe_code") || l == "unsafe_code,");
            assert!(
                lifted,
                "{file}:{}: an unsafe block not in a function lifted on its own",
                i + 1
            );
            assert!(
                lines[..i].iter().rev().take(8).any(|l| l.contains("// SAFETY:")),
                "{file}:{}: no SAFETY comment",
                i + 1
            );
        }
    }
}

/// The oldest macOS the backend reads (ADR-0029). `connect` refuses an
/// older one; everything called on any version from it is in
/// [`MACOS_CALLS`] at or below it, and anything newer is behind its check.
const MACOS_MINIMUM: (u32, u32) = (11, 0);

/// Every Apple function and selector `macos.rs` calls, and the macOS that
/// brought it (Apple's documentation). The snake-case ones are objc2's
/// names for Core Foundation, Core Graphics and Core Video functions.
const MACOS_CALLS: &[(&str, (u32, u32))] = &[
    // Mach absolute clock and timebase, available since the first macOS X release.
    ("mach_absolute_time", (10, 0)),
    ("mach_timebase_info", (10, 0)),
    // NSScreen
    ("screens", (10, 0)),
    ("frame", (10, 0)),
    ("deviceDescription", (10, 0)),
    ("colorSpace", (10, 6)),
    ("backingScaleFactor", (10, 7)),
    ("maximumExtendedDynamicRangeColorComponentValue", (10, 11)),
    ("localizedName", (10, 15)),
    ("maximumPotentialExtendedDynamicRangeColorComponentValue", (10, 15)),
    ("maximumReferenceExtendedDynamicRangeColorComponentValue", (10, 15)),
    ("minimumRefreshInterval", (12, 0)),
    ("maximumRefreshInterval", (12, 0)),
    ("displayUpdateGranularity", (12, 0)),
    ("maximumFramesPerSecond", (12, 0)),
    // NSColorSpace, NSDictionary, NSNumber, NSNotificationCenter
    ("ICCProfileData", (10, 0)),
    ("objectForKey", (10, 0)),
    ("unsignedIntValue", (10, 0)),
    ("defaultCenter", (10, 0)),
    ("addObserverForName_object_queue_usingBlock", (10, 6)),
    ("removeObserver", (10, 0)),
    // Core Graphics, ColorSync, Core Foundation
    ("CGDisplayCopyDisplayMode", (10, 6)),
    ("refresh_rate", (10, 6)),
    ("CGDisplayCreateUUIDFromDisplayID", (10, 7)),
    ("uuid_bytes", (10, 0)),
    // Core Video
    ("create_with_cg_display", (10, 4)),
    ("set_output_callback", (10, 4)),
    ("start", (10, 4)),
    ("stop", (10, 4)),
    ("is_running", (10, 4)),
    ("CVGetCurrentHostTime", (10, 4)),
    ("CVGetHostClockFrequency", (10, 4)),
    // NSEvent, NSWindow, NSView, NSProcessInfo: the scroll tap
    ("addLocalMonitorForEventsMatchingMask_handler", (10, 6)),
    ("removeMonitor", (10, 6)),
    // The tapped window, held weakly (NSApplication).
    ("sharedApplication", (10, 0)),
    // The application's activity and its reopen Apple Event (NSApplication, NSAppleEventManager).
    ("isActive", (10, 0)),
    ("sharedAppleEventManager", (10, 0)),
    // The time of a double click (NSEvent).
    ("doubleClickInterval", (10, 6)),
    // The input method lets go of what it composes (NSTextInputContext).
    ("currentInputContext", (10, 6)),
    ("discardMarkedText", (10, 6)),
    ("windows", (10, 0)),
    ("window", (10, 0)),
    ("locationInWindow", (10, 0)),
    ("contentView", (10, 0)),
    ("convertPoint_fromView", (10, 0)),
    ("momentumPhase", (10, 7)),
    ("scrollingDeltaX", (10, 7)),
    ("scrollingDeltaY", (10, 7)),
    ("hasPreciseScrollingDeltas", (10, 7)),
    ("modifierFlags", (10, 0)),
    ("pressedMouseButtons", (10, 6)),
    ("processInfo", (10, 0)),
    ("systemUptime", (10, 6)),
    // Window resize, layer traversal and transactions (ADR-0049).
    ("setDisableActions", (10, 5)),
    ("setContentsGravity", (10, 5)),
    ("setActions", (10, 5)),
    ("contentsAreFlipped", (10, 5)),
    ("setPresentsWithTransaction", (10, 11)),
    ("contentsScale", (10, 7)),
    ("contentsGravity", (10, 5)),
    ("setFrame_display", (10, 0)),
    ("inLiveResize", (10, 6)),
    ("windowNumber", (10, 0)),
    ("makeKeyAndOrderFront", (10, 0)),
    // The unified title bar: an empty toolbar and its style.
    ("setToolbar", (10, 0)),
    ("setToolbarStyle", (11, 0)),
    ("toolbar", (10, 0)),
    ("setVisible", (10, 0)),
    // Where the window's buttons are (NSWindow, NSView).
    ("standardWindowButton", (10, 2)),
    ("superview", (10, 0)),
    ("isFlipped", (10, 0)),
    ("convertRect_toView", (10, 0)),
    ("bounds", (10, 0)),
    ("CGEvent", (10, 5)),
    ("eventWithCGEvent", (10, 5)),
    (
        "mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure",
        (10, 0),
    ),
    // The pointer during a file drag from another app, where winit gives
    // none (on_drop_files, 4731ccdc; NSWindow).
    ("mouseLocationOutsideOfEventStream", (10, 0)),
    // Window drag (WINDOW-DRAG, D465): the press that started it, the drag
    // and the double click on the title bar (NSApplication, NSEvent,
    // NSWindow, NSUserDefaults).
    ("currentEvent", (10, 0)),
    ("clickCount", (10, 0)),
    ("isMovable", (10, 6)),
    ("styleMask", (10, 0)),
    ("performWindowDragWithEvent", (10, 11)),
    ("isVisible", (10, 0)),
    ("standardUserDefaults", (10, 0)),
    ("stringForKey", (10, 0)),
    ("performMiniaturize", (10, 0)),
    ("performZoom", (10, 0)),
    ("mainQueue", (10, 6)),
    ("addOperationWithBlock", (10, 6)),
    // Rung 1: the app owns its title-bar strip (objc runtime, NSWindow, NSView).
    ("class_addMethod", (10, 5)),
    ("titlebarAppearsTransparent", (10, 10)),
    ("isOpaque", (10, 0)),
    // The live check reads what the strip answers and whether it may post HID events.
    ("mouseDownCanMoveWindow", (10, 0)),
    ("CGPreflightPostEventAccess", (10, 15)),
    // The live close check quits by ⌘Q and by the app menu (NSEvent, NSApplication, NSMenu, NSMenuItem).
    (
        "keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode",
        (10, 0),
    ),
    ("mainMenu", (10, 0)),
    ("itemAtIndex", (10, 0)),
    ("itemArray", (10, 0)),
    ("keyEquivalent", (10, 0)),
    ("performActionForItemAtIndex", (10, 0)),
    // The live dark mode check shows this process light or dark (NSAppearance, NSApplication).
    ("appearanceNamed", (10, 9)),
    ("setAppearance", (10, 14)),
];

/// What `macos.rs` must not call at all, and why.
const MACOS_REFUSED: &[(&str, &str)] = &[(
    "CGDirectDisplayID",
    "NSScreen's `CGDirectDisplayID` is macOS 26: an unrecognized selector before it; read `NSScreenNumber`",
)];

/// Each name called in `text` (an identifier followed by `(`), with its
/// line, that looks like Apple's: a selector (lower camel case) or a C
/// function of Core Graphics, Core Video, Core Foundation or AppKit.
fn apple_calls(text: &str) -> Vec<(usize, String)> {
    let mut calls = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let mut name = String::new();
        for c in code(line).chars() {
            if c.is_ascii_alphanumeric() || c == '_' {
                name.push(c);
                continue;
            }
            let selector =
                name.starts_with(|c: char| c.is_ascii_lowercase()) && name.contains(|c: char| c.is_ascii_uppercase());
            let function = ["CG", "CV", "CF", "NS"].iter().any(|p| name.starts_with(p))
                && name.chars().nth(2).is_some_and(|c| c.is_ascii_uppercase());
            if c == '(' && (selector || function) {
                calls.push((i, name.clone()));
            }
            name.clear();
        }
    }
    calls
}

#[test]
fn every_apple_call_of_the_macos_backend_has_its_version_and_its_check() {
    let text = shipped(include_str!("../src/macos.rs"));
    let lines: Vec<String> = text.lines().map(code).collect();
    for (line, name) in apple_calls(text) {
        if let Some((_, why)) = MACOS_REFUSED.iter().find(|(n, _)| *n == name) {
            panic!("macos.rs:{}: `{name}` is called: {why}", line + 1);
        }
        assert!(
            MACOS_CALLS.iter().any(|(n, _)| *n == name),
            "macos.rs:{}: `{name}` is not in MACOS_CALLS: add it with the macOS that brought it",
            line + 1
        );
    }
    let calls = |name: &str| -> Vec<usize> {
        let pattern = format!("{name}(");
        (0..lines.len())
            .filter(|i| {
                let l = &lines[*i];
                l.match_indices(&pattern)
                    .any(|(at, _)| !l[..at].ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_'))
            })
            .collect()
    };
    for (name, since) in MACOS_CALLS {
        let uses = calls(name);
        assert!(
            !uses.is_empty(),
            "`{name}` is listed and not called: drop it from MACOS_CALLS"
        );
        if *since <= MACOS_MINIMUM {
            continue;
        }
        for at in uses {
            // Up to the function it is in: a check for its version first.
            let checked = lines[..at]
                .iter()
                .rev()
                .take_while(|l| !l.trim_start().starts_with("fn ") && !l.contains(" fn "))
                .filter_map(|l| l.split("available!(macos = ").nth(1))
                .filter_map(|v| {
                    let v = v.split(')').next()?;
                    let (major, minor) = v.split_once('.')?;
                    Some((major.trim().parse::<u32>().ok()?, minor.trim().parse::<u32>().ok()?))
                })
                .any(|checked| checked >= *since);
            assert!(
                checked,
                "macos.rs:{}: `{name}` (macOS {}.{}) is called with no `available!(macos = …)` for it in its function",
                at + 1,
                since.0,
                since.1
            );
        }
    }
}

/// What a site's soundness rests on beyond its count: the toolkit's XCB
/// connection is adopted without being closed on drop (site 11), and a panic
/// caught in the display link's callback is forgotten, never dropped there
/// (site 8: a payload's `Drop` could unwind into Core Video).
#[test]
fn the_arguments_the_sites_rest_on_are_kept() {
    let x11 = shipped(include_str!("../src/x11.rs"));
    assert!(
        x11.contains("XCBConnection::from_raw_xcb_connection(connection.as_ptr(), false)"),
        "x11.rs: the adopted connection must not be disconnected on drop"
    );
    let macos = shipped(include_str!("../src/macos.rs"));
    assert!(
        macos.contains("std::mem::forget(payload);"),
        "macos.rs: a caught panic's payload is forgotten in the callback"
    );
}

#[test]
fn the_minimum_macos_is_what_connect_checks_and_the_adr_states() {
    let (major, minor) = MACOS_MINIMUM;
    let text = include_str!("../src/macos.rs");
    assert!(
        text.contains(&format!("if !available!(macos = {major}.{minor}) {{")),
        "macos.rs: connect refuses a macOS before {major}.{minor}"
    );
    let adr = include_str!("../../../docs/adr/0029-one-crate-holds-the-os-display-boundary.md");
    assert!(adr.contains(&format!("macOS {major}")), "ADR-0029 states the minimum");
}
