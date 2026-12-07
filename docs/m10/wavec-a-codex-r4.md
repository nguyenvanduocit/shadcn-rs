Codex Astra r4 on wave C (a): FAIL 8
1. build: gui-display/src/scroll.rs:79 ScrollPhases::connect VecDeque element type inferred only in macOS branch → E0282 on non-macOS (Ubuntu CI).
2. jump ordering: native wheel stamped before a jump reaching compositor after the jump committed → new latch adopts current generation without comparing timestamp with the jump → delayed notch moves list away from target; delayed finger begin starts a gesture that should be refused. compositor/mod.rs:883.
3. rebase at edge: compositor keeps only displacement that survived clamping against the old offset; list at bottom, UI jumps to middle, notch down before commit → clamped to 0, post-jump notch lost. compositor/scroll.rs:432. (Store raw intent, clamp at apply.)
4. wheel accounting: sending main frame clears `steps` before UI acknowledges; post-jump notch under old generation rejected by UI → rebase resends displacement but steps gone → missed wheel notification. compositor/scroll.rs:676, interact.rs:1757. (Clear on ack by sequence.)
5. native identity: app-wide NSEvent monitor pairs by oldest matching delta+precision; zero-delta Ended to another view then zero-delta Began here consumes stale Ended + timestamp. gui-display/src/scroll.rs:118. (Pair by window + event identity.)
6. gesture termination: zero-delta begin over a list finds no target (routing predicates require movement) → wheel_input returns before stopping previous fling; touch-to-stop doesn't stop. compositor/mod.rs:797, 1013.
7. replay: replay loop reduces wheel_input to == Wheeled::Scrolled, discarding Wheeled::Ui(target, step) → recorded wheel over a declining handler not replayed. compositor/replay.rs:221.
8. input cost: every forwarded wheel searches 0..frame.nodes.len() for target incl. held gestures (20,000 checks per trackpad sample). interact.rs:2559.
Agreed: an explicit absolute jump superseding earlier movement is right (Chromium property_tree.cc:1848).
