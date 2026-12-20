//! The field lint (ADR-0034, S7, reviews r17 and r18): no field of `gui`,
//! `primitives` or `shadcn` holds interior mutability a check could write
//! live through `&`, but those listed here with why. State that differs by
//! world lives in a registry piece, or in a cell of one world
//! (`engine::WorldCell`, `engine::WorldRefCell`), whose type refuses a write
//! from a world that did not make it; neither is a hit. There is no "per
//! world" reason to give: review r18 found two such reasons false (a check's
//! layout tree publishing into live `Members`, a check's read counting on a
//! live registry).
//!
//! By type, parsed with `syn` over every library file of the three crates
//! (`#[cfg(test)]` items, and the files of modules declared under one,
//! aside). A hit is a field (of a
//! struct, or of an enum's variant, named or by index) whose type holds a
//! `Cell`, `RefCell`, `OnceCell`, `UnsafeCell`, `Mutex`, `RwLock`,
//! `OnceLock`, `LazyCell`, `LazyLock` or an atomic, at any depth (`Rc<..>`,
//! `Vec<..>`), or through a type alias the crate declares (followed to any
//! depth). Items a macro invocation declares are read when its body parses
//! as items (`fork_data_struct!`).
//!
//! What it does not see: a cell a closure captures (a field of type
//! `Rc<dyn Fn>`), which is app heap under the render-purity contract
//! (ADR-0034, S7, "What a check isolates"), and the kept-closure lint's.

#[path = "common/sources.rs"]
mod sources;

use gui::hash::Map;
use std::collections::BTreeSet;

use syn::visit::Visit;

/// The reason a field may hold a cell across forks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ForkPolicyReason {
    /// Set as the value is made and never changed after, or a memo of a
    /// pure function of the value that holds it (equal on a hit and a
    /// miss, so a check that fills it writes what live would).
    Immutable,
    /// The plumbing of one thread no check runs on or reaches (a worker's,
    /// the render or compositor thread's, the platform's, the GPU's), or the
    /// pipeline's own, which runs the check and is never lent to it: the
    /// reason names the thread and why no check reaches it.
    Plumbing,
    /// The world switch itself: the registry's cells, which a check reaches
    /// only through the switch (ADR-0034, S1, S6). Only in
    /// [`MECHANISM_FILES`].
    Mechanism,
    /// Bookkeeping of a `[Shared]` piece's value (ADR-0034, S1): a
    /// process-wide table of values no world changes once made, held
    /// outside every world; the reason names the piece and why no world
    /// reads the count.
    Shared,
}

/// The files of the world switch: the only ones a [`ForkPolicyReason::Mechanism`] entry
/// may name.
const MECHANISM_FILES: &[&str] = &["gui:engine.rs", "gui:engine/log_key.rs", "gui:engine/world_cell.rs"];

/// Every field that holds a cell: `(crate:file, Type.field, why, reason)`.
#[rustfmt::skip] // A table: one field a line.
const FIELDS: &[(&str, &str, ForkPolicyReason, &str)] = &[
    // Set once, by type, or a memo of a pure function of its holder.
    ("gui:icon.rs", "SvgIcon.drawing", ForkPolicyReason::Immutable, "a `OnceLock`: the icon's paths, read from its `static` SVG once"),
    ("gui:canvas/mod.rs", "PathBody.levels", ForkPolicyReason::Immutable, "the path simplified per level: a pure function of the path and the level, the last few kept"),
    ("gui:clip.rs", "HitIndex.placed", ForkPolicyReason::Immutable, "the spaces placed for the frames hit last: a pure function of the index and the frame's key"),
    ("gui:field.rs", "Owner.kind", ForkPolicyReason::Immutable, "a recorded owner's kind: 0 until first read, then `profile::site::kind_of` of its own `what`, a pure function of the owner"),
    ("gui:layout/frame.rs", "Frame.publication_order", ForkPolicyReason::Immutable, "the frame's entries in paint order, rebuilt from its slots whenever its slot log moved: a pure function of the frame"),
    ("gui:text/case.rs", "DisplayText.source_graphemes", ForkPolicyReason::Immutable, "a `OnceLock`: the grapheme checkpoints of the source the case cache keys this value by (`TextCases::get`)"),
    ("gui:text/mod.rs", "Shaped.graphemes", ForkPolicyReason::Immutable, "a `OnceLock`: the grapheme checkpoints of the shaped piece's own text"),
    ("shadcn:card.rs", "CardFooters.direct", ForkPolicyReason::Immutable, "set by `footer` while `card`'s parts build the card, never after; its frame binding only reads it"),
    ("shadcn:card.rs", "CardFooters.sections", ForkPolicyReason::Immutable, "a `OnceCell`: the card's section footer registry, made while `card`'s parts build it"),
    ("shadcn:card.rs", "FooterOwner::Section.0", ForkPolicyReason::Immutable, "a borrow of one `section` call's stack flag, set by the parts built inside it and read as it returns"),
    ("shadcn:card.rs", "SectionScope.needs_footer_owner", ForkPolicyReason::Immutable, "a borrow of one `section` call's stack flag, set by the parts built inside it and read as it returns"),
    // One thread's plumbing, or the pipeline's own: no check runs on it or reaches it.
    ("gui:access/announcement.rs", "Withdrawal.queue", ForkPolicyReason::Plumbing, "weak live speech queue; Ends routes withdrawal to the creating world"),
    ("gui:app.rs", "Pipeline.speech", ForkPolicyReason::Plumbing, "the pipeline's access delivery state; forked code cannot publish, consume its wake or clear the live queue"),
    ("gui:focus.rs", "WindowWork.speech", ForkPolicyReason::Plumbing, "weak link to this window's pipeline-owned speech queue; attachment and lookup refuse forks"),
    ("gui:canvas/planner.rs", "Shared.queue", ForkPolicyReason::Plumbing, "the planner's worker pool: the UI thread hands work to its workers"),
    ("gui:chunk/readback.rs", "Flight.state", ForkPolicyReason::Plumbing, "a readback's map state, set by the GPU's map callback (the render thread's device)"),
    ("gui:chunk/series.rs", "Page.data", ForkPolicyReason::Plumbing, "a page the render thread reads to upload; private (ADR-0035, D5), read through `Page::with`, written only through `&mut SeriesState`, its signal's, which a check cannot write live"),
    ("gui:chunk/timing.rs", "Set.done", ForkPolicyReason::Plumbing, "a timing query set's map state, set by the GPU's map callback (the render thread)"),
    ("gui:chunk/timing.rs", "Set.mapped", ForkPolicyReason::Plumbing, "a timing query set's map state, set by the GPU's map callback (the render thread)"),
    ("gui:clip.rs", "HitView.walks", ForkPolicyReason::Plumbing, "the compositor's count of chains walked, lent to one hit query (the compositor thread)"),
    ("gui:compositor/mod.rs", "Compositor.chain_walks", ForkPolicyReason::Plumbing, "the compositor thread's count of clip chains walked"),
    ("gui:compositor/mod.rs", "Compositor.first", ForkPolicyReason::Plumbing, "the compositor thread's frame for input before the first present, made once a commit"),
    ("gui:compositor/mod.rs", "OnScreen.timeline", ForkPolicyReason::Plumbing, "frames on screen: written by the compositor thread, read by the threads that stamp input"),
    ("gui:compositor/mod.rs", "OnScreen.told", ForkPolicyReason::Plumbing, "whether the UI thread was told of frames: the compositor thread's"),
    ("gui:compositor/thread.rs", "RenderThread.log", ForkPolicyReason::Plumbing, "the render thread's frame statistics"),
    ("gui:devtools.rs", "Attached.again", ForkPolicyReason::Plumbing, "the pipeline's own devtools: commands run again after a present, on the UI thread outside any check"),
    ("gui:devtools.rs", "Attached.inbox", ForkPolicyReason::Plumbing, "the pipeline's own devtools: requests from its socket thread, taken by the pipeline outside any check"),
    ("gui:field.rs", "SessionState.closing", ForkPolicyReason::Plumbing, "the field recorder's session: closing is set by the platform at shutdown; the UI side writes only through `field::with_live`, which returns unless `field_world_is_live`"),
    ("gui:field.rs", "SessionState.journal", ForkPolicyReason::Plumbing, "the field recorder's incident journal, shared with its writer thread; written by `Sender::incident` only through `field::with_live`, which returns unless `field_world_is_live`"),
    ("gui:field.rs", "SessionState.lossy", ForkPolicyReason::Plumbing, "the field recorder's queue overflow flag, read by its writer thread; set only through `field::with_live`, which returns unless `field_world_is_live`"),
    ("gui:field.rs", "SessionState.pending", ForkPolicyReason::Plumbing, "the field recorder's journal-waiting flag, taken by its writer thread; set only through `field::with_live`, which returns unless `field_world_is_live`"),
    ("gui:field.rs", "SessionState.thread_failed", ForkPolicyReason::Plumbing, "set by the render and UI threads' `ThreadExit` as a thread unwinds, read by the platform at shutdown; no check reaches it"),
    ("gui:field/replay.rs", "Origins.cancelled", ForkPolicyReason::Plumbing, "the replay watchdog thread's stop flag, set only by `watch_result`; the replay UI thread only reads it"),
    ("gui:field/replay.rs", "Origins.now", ForkPolicyReason::Plumbing, "the replay UI's scripted input clock, written only by `publish_time`, which returns unless `field_world_is_live`"),
    ("gui:field/replay.rs", "Origins.progress", ForkPolicyReason::Plumbing, "the replay driver's progress, read by its watchdog thread; written by `phase`/`begin_line`/`start_frame` through `published`, which returns unless `field_world_is_live`"),
    ("gui:gpu/mod.rs", "GpuRenderer.lost", ForkPolicyReason::Plumbing, "the render thread's device-lost flag, set by wgpu's callback"),
    ("gui:gpu/mod.rs", "GpuRenderer.wake", ForkPolicyReason::Plumbing, "the render thread's wake, set by the window"),
    ("gui:gpu/mod.rs", "Remake.wake", ForkPolicyReason::Plumbing, "the render thread's wake for a remade device"),
    ("gui:list/view.rs", "Shared.finished", ForkPolicyReason::Plumbing, "a list view's worker thread's count of builds; the UI side asks only live (`Inner::ask` returns in a check)"),
    ("gui:list/view.rs", "Shared.latest", ForkPolicyReason::Plumbing, "a list view's worker thread's latest request; the UI side asks only live (`Inner::ask` returns in a check)"),
    ("gui:list/view.rs", "Shared.slot", ForkPolicyReason::Plumbing, "a list view's worker thread's job slot; the UI side asks only live (`Inner::ask` returns in a check)"),
    ("gui:mailbox.rs", "Bell.wake", ForkPolicyReason::Plumbing, "a window's wake, installed from its UI loop; BELLS is Fresh, Sender::send rejects fork delivery, and Ends routes live last-sender notifications back to live"),
    ("gui:mailbox.rs", "Bell.closed", ForkPolicyReason::Plumbing, "sender refusal and worker cancellation: forget writes only bells from Fresh BELLS, and only live spawn lends its flag to closed_by; Task::cancel returns in a fork"),
    ("gui:mailbox.rs", "Bell.ended", ForkPolicyReason::Plumbing, "last-sender notification: Ends<LastSender> runs end in the bell's world, queuing a captured live bell's end until live resumes"),
    ("gui:mailbox.rs", "Bell.gone", ForkPolicyReason::Plumbing, "UI retirement bit written by forget through Fresh BELLS; a fork's retire or release cannot find a live bell"),
    ("gui:mailbox.rs", "Bell.sent", ForkPolicyReason::Plumbing, "sending-thread channel accounting: Sender::send returns before sending or counting in a fork"),
    ("gui:mailbox.rs", "Bell.taken", ForkPolicyReason::Plumbing, "UI channel accounting: run returns in a fork before it takes a drain from Fresh BOXES, and held deliveries run from Fresh POST outside forks"),
    ("gui:mailbox.rs", "Waiting.0", ForkPolicyReason::Plumbing, "held-value count allocated by closed_by and reached through Fresh BOXES and POST; Ends routes the decrement to the creating world"),
    ("gui:port.rs", "Cancel.0", ForkPolicyReason::Plumbing, "worker cancellation flag: Task::cancel rejects fork writes; spawn's fork path creates and sets its own flag, and mailbox retirement writes only a bell found in Fresh BELLS"),
    ("gui:port.rs", "Entry.deliver", ForkPolicyReason::Plumbing, "UI callback borrow: Port::post returns in a fork before looking up Fresh PORTS; a held post resumes only from Fresh POST outside forks"),
    ("gui:port.rs", "Entry.queued", ForkPolicyReason::Plumbing, "UI reentrant-delivery queue: only deliver mutates it, through a Fresh PORTS entry reached by a live post or live held-post drain"),
    ("gui:port.rs", "Entry.running", ForkPolicyReason::Plumbing, "UI reentrant-delivery flag: only deliver and its stack guard write it; a fork cannot reach the live entry through Fresh PORTS"),
    ("gui:port.rs", "Entry.waiting", ForkPolicyReason::Plumbing, "UI held-post count: post returns in a fork; the held entry's drop looks up its id through Fresh PORTS, and the held entry itself lives in Fresh POST"),
    ("gui:port.rs", "Running.0", ForkPolicyReason::Plumbing, "stack guard of a live UI port delivery, scoped to deliver and borrowing only its own Fresh PORTS entry's running flag"),
    ("gui:port.rs", "Task.answered", ForkPolicyReason::Plumbing, "UI answer flag written only by the live spawn mailbox handler; spawn in a fork returns before registering a mailbox and mailbox run declines fork delivery"),
    ("gui:window.rs", "Diagnostics.log", ForkPolicyReason::Plumbing, "`spawn`'s argument, taken apart as it starts: the offscreen window's render thread's frame statistics (`Offscreen.log`, `RenderThread.log`)"),
    ("gui:window.rs", "Offscreen.log", ForkPolicyReason::Plumbing, "an offscreen window's render thread's frame statistics"),
    ("gui:window.rs", "Platform.tapped", ForkPolicyReason::Plumbing, "the platform thread's event loop: scroll events its tap took, taken in before the next event"),
    ("gui:window.rs", "RenderLink.latency", ForkPolicyReason::Plumbing, "`InputLatencies`: the UI thread's message loop records each input as it takes it, between turns, outside any check"),
    ("gui:window.rs", "Threads.forwarded", ForkPolicyReason::Plumbing, "`InputLatencies`: what input waited on the render thread, recorded there"),
    ("gui:window.rs", "Threads.latency", ForkPolicyReason::Plumbing, "`InputLatencies`: the UI thread's message loop records each input as it takes it, between turns, outside any check"),
    ("gui:window.rs", "Threads.priorities", ForkPolicyReason::Plumbing, "each window thread's scheduling, set by that thread as it starts"),
    ("gui:component/control.rs", "Rows.retired", ForkPolicyReason::Plumbing, "the live profile's retired rows, shared with `FIELD`'s detectors: a check's cold copy of the instance (`Instance::cold_copy`, `Rows::clone`) starts with none, so it fills its own"),
    ("gui:compositor/present.rs", "InputIds.0", ForkPolicyReason::Plumbing, "the render thread's input sequence, shared with the platform's input route (`Forwarding.ids`)"),
    ("gui:compositor/present.rs", "PresentCounts.closed", ForkPolicyReason::Plumbing, "a present channel's counts, shared by the render thread that sends and the consumer thread that drains"),
    ("gui:compositor/present.rs", "PresentCounts.dropped", ForkPolicyReason::Plumbing, "a present channel's counts, shared by the render thread that sends and the consumer thread that drains"),
    ("gui:compositor/present.rs", "PresentCounts.gpu_lost", ForkPolicyReason::Plumbing, "a present channel's counts, shared by the render thread that sends and the consumer thread that drains"),
    ("gui:compositor/present.rs", "PresentCounts.members", ForkPolicyReason::Plumbing, "a present channel's counts, shared by the render thread that sends and the consumer thread that drains"),
    ("gui:compositor/present.rs", "PresentCounts.pending", ForkPolicyReason::Plumbing, "a present channel's counts, shared by the render thread that sends and the consumer thread that drains"),
    ("gui:compositor/resize.rs", "Sync.inner", ForkPolicyReason::Plumbing, "the live-resize rendezvous between the platform and render threads (ADR-0049)"),
    ("gui:compositor/resize.rs", "Sync.status", ForkPolicyReason::Plumbing, "the live-resize rendezvous between the platform and render threads (ADR-0049)"),
    ("gui:compositor/thread.rs", "Forwarding.route", ForkPolicyReason::Plumbing, "the input route, under one lock for the platform and compositor threads"),
    ("gui:devtools.rs", "Local.to_ui", ForkPolicyReason::Plumbing, "the pipeline's own devtools inbox, set by `connect` as the window starts, outside any check; `ask` only clones it, and `Sender::send` returns in a fork"),
    ("gui:devtools.rs", "Ticket.0", ForkPolicyReason::Plumbing, "a devtools request's settlement, shared by its socket thread and the pipeline, which takes requests outside any check"),
    ("gui:field/replay.rs", "Origins.ended", ForkPolicyReason::Plumbing, "the replay's end, set only by `Ended` as `execute` returns (the driver, outside any check); its threads only read it"),
    ("gui:grid/row.rs", "RowPicture.glyphs", ForkPolicyReason::Plumbing, "the paint's scratch: `Painter` shapes a drawing then draws it in one step (paint.rs, `Content::Drawn`), so what one painter leaves no other draw reads"),
    ("gui:layout/engine/attr.rs", "Attr.below", ForkPolicyReason::Plumbing, "a thread's layout op recording, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:layout/engine/attr.rs", "Attr.cause", ForkPolicyReason::Plumbing, "a thread's layout op recording, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:layout/engine/attr.rs", "Attr.clock", ForkPolicyReason::Plumbing, "a thread's layout op recording, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:layout/engine/attr.rs", "Attr.epoch", ForkPolicyReason::Plumbing, "a thread's layout op recording, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:layout/engine/attr.rs", "Attr.flags", ForkPolicyReason::Plumbing, "a thread's layout op recording, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:layout/engine/attr.rs", "Attr.home", ForkPolicyReason::Plumbing, "a thread's layout op recording, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:layout/engine/attr.rs", "Attr.on", ForkPolicyReason::Plumbing, "a thread's layout op recording, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:layout/engine/attr.rs", "Attr.pass", ForkPolicyReason::Plumbing, "a thread's layout op recording, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:layout/engine/attr.rs", "Attr.phase", ForkPolicyReason::Plumbing, "a thread's layout op recording, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:layout/engine/attr.rs", "Attr.ran", ForkPolicyReason::Plumbing, "a thread's layout op recording, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:layout/engine/attr.rs", "Attr.shape_key", ForkPolicyReason::Plumbing, "a thread's layout op recording, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:layout/engine/attr.rs", "Attr.site", ForkPolicyReason::Plumbing, "a thread's layout op recording, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:layout/engine/reads.rs", "In.reads", ForkPolicyReason::Plumbing, "a borrow of one layout run's read recorder, a stack local of `run_own` or a probe: a check's run makes its own, and no `In` outlives its run"),
    ("gui:layout/engine/trace.rs", "Pass.epoch", ForkPolicyReason::Plumbing, "the testing feature's layout trace: a tree's root makes its pass epoch in `Trace::begin`, its one writer, and a check lays out a tree of its own (`layout_carrying`)"),
    ("gui:layout/engine/trace.rs", "Trace.epoch", ForkPolicyReason::Plumbing, "the testing feature's layout trace: a tree's root makes its pass epoch in `Trace::begin`, its one writer, and a check lays out a tree of its own (`layout_carrying`)"),
    ("gui:layout/engine/trace.rs", "Trace.root_epoch", ForkPolicyReason::Plumbing, "the testing feature's layout trace: a tree's root makes its pass epoch in `Trace::begin`, its one writer, and a check lays out a tree of its own (`layout_carrying`)"),
    ("gui:layout/frame.rs", "Charged.recorded_in", ForkPolicyReason::Plumbing, "the paint that first recorded a frame node, written only by `Painter::record`; a check paints only the frame it lays out cold (`Painter::cold`) and reads the live one alone (`inspect::cold_diff`)"),
    ("gui:layout/leaf.rs", "WorkerSlot.0", ForkPolicyReason::Plumbing, "a layout pool thread's idle text system, in its own `[Fresh]` IDLE; the UI thread reaches them (`WARM`) only in `end_pass` after a pass that dispatched, which a cold frame never does"),
    ("gui:mailbox.rs", "Bell.end_taken", ForkPolicyReason::Plumbing, "UI end observation: `let_go` returns in a fork before it reaches a bell in Fresh BELLS"),
    ("gui:profile/pool.rs", "Shared.closed", ForkPolicyReason::Plumbing, "the record pool's counts, shared by the UI side's `Out` and the consumer thread; an `Out` is held only by the live `FIELD` (a check's is fresh, with none)"),
    ("gui:profile/pool.rs", "Shared.dropped", ForkPolicyReason::Plumbing, "the record pool's counts, shared by the UI side's `Out` and the consumer thread; an `Out` is held only by the live `FIELD` (a check's is fresh, with none)"),
    ("gui:profile/pool.rs", "Shared.feed_gone", ForkPolicyReason::Plumbing, "the record pool's counts, shared by the UI side's `Out` and the consumer thread; an `Out` is held only by the live `FIELD` (a check's is fresh, with none)"),
    ("gui:profile/pool.rs", "Shared.pending", ForkPolicyReason::Plumbing, "the record pool's counts, shared by the UI side's `Out` and the consumer thread; an `Out` is held only by the live `FIELD` (a check's is fresh, with none)"),
    ("gui:profile/pool.rs", "Shared.ui_lock_tries", ForkPolicyReason::Plumbing, "the record pool's counts, shared by the UI side's `Out` and the consumer thread; an `Out` is held only by the live `FIELD` (a check's is fresh, with none)"),
    ("gui:profile/pool.rs", "Shared.waiter", ForkPolicyReason::Plumbing, "the record pool's counts, shared by the UI side's `Out` and the consumer thread; an `Out` is held only by the live `FIELD` (a check's is fresh, with none)"),
    ("gui:profile/pool.rs", "Shared.wakes", ForkPolicyReason::Plumbing, "the record pool's counts, shared by the UI side's `Out` and the consumer thread; an `Out` is held only by the live `FIELD` (a check's is fresh, with none)"),
    ("gui:profile/pool.rs", "Shared.woken", ForkPolicyReason::Plumbing, "the record pool's counts, shared by the UI side's `Out` and the consumer thread; an `Out` is held only by the live `FIELD` (a check's is fresh, with none)"),
    ("gui:profile/pool.rs", "Sink.0", ForkPolicyReason::Plumbing, "the UI side of a pool, taken once by the live UI thread's attach; `Sink::attach` refuses forks, so a check never takes the `Out`"),
    ("gui:profile/span.rs", "Profiler.busy", ForkPolicyReason::Plumbing, "the UI thread's span profiler, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:profile/span.rs", "Profiler.epochs", ForkPolicyReason::Plumbing, "the UI thread's span profiler, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:profile/span.rs", "Profiler.now", ForkPolicyReason::Plumbing, "the UI thread's span profiler, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:profile/span.rs", "Profiler.scripted", ForkPolicyReason::Plumbing, "the UI thread's span profiler, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:profile/span.rs", "Profiler.shared", ForkPolicyReason::Plumbing, "the UI thread's span profiler, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:profile/span.rs", "Profiler.stack", ForkPolicyReason::Plumbing, "the UI thread's span profiler, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:profile/span.rs", "Profiler.tally", ForkPolicyReason::Plumbing, "the UI thread's span profiler, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:profile/span.rs", "Profiler.timed", ForkPolicyReason::Plumbing, "the UI thread's span profiler, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:profile/span.rs", "Profiler.touches", ForkPolicyReason::Plumbing, "the UI thread's span profiler, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:profile/wire.rs", "Field.acc", ForkPolicyReason::Plumbing, "the thread's profile, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:profile/wire.rs", "Field.binding", ForkPolicyReason::Plumbing, "the thread's profile, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:profile/wire.rs", "Field.cause", ForkPolicyReason::Plumbing, "the thread's profile, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:profile/wire.rs", "Field.claims", ForkPolicyReason::Plumbing, "the thread's profile, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:profile/wire.rs", "Field.crossed", ForkPolicyReason::Plumbing, "the thread's profile, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:profile/wire.rs", "Field.detectors", ForkPolicyReason::Plumbing, "the thread's profile, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:profile/wire.rs", "Field.handler", ForkPolicyReason::Plumbing, "the thread's profile, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:profile/wire.rs", "Field.input", ForkPolicyReason::Plumbing, "the thread's profile, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:profile/wire.rs", "Field.last_body", ForkPolicyReason::Plumbing, "the thread's profile, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:profile/wire.rs", "Field.mark", ForkPolicyReason::Plumbing, "the thread's profile, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:profile/wire.rs", "Field.names", ForkPolicyReason::Plumbing, "the thread's profile, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:profile/wire.rs", "Field.number", ForkPolicyReason::Plumbing, "the thread's profile, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:profile/wire.rs", "Field.on", ForkPolicyReason::Plumbing, "the thread's profile, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:profile/wire.rs", "Field.out", ForkPolicyReason::Plumbing, "the thread's profile, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:profile/wire.rs", "Field.page", ForkPolicyReason::Plumbing, "the thread's profile, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:profile/wire.rs", "Field.pages", ForkPolicyReason::Plumbing, "the thread's profile, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:profile/wire.rs", "Field.pages_now", ForkPolicyReason::Plumbing, "the thread's profile, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:profile/wire.rs", "Field.pages_outside", ForkPolicyReason::Plumbing, "the thread's profile, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:profile/wire.rs", "Field.parked", ForkPolicyReason::Plumbing, "the thread's profile, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:profile/wire.rs", "Field.recording", ForkPolicyReason::Plumbing, "the thread's profile, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:profile/wire.rs", "Field.row_flags", ForkPolicyReason::Plumbing, "the thread's profile, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:profile/wire.rs", "Field.scratch", ForkPolicyReason::Plumbing, "the thread's profile, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:profile/wire.rs", "Field.seq", ForkPolicyReason::Plumbing, "the thread's profile, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:profile/wire.rs", "Field.site", ForkPolicyReason::Plumbing, "the thread's profile, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:profile/wire.rs", "Field.sites", ForkPolicyReason::Plumbing, "the thread's profile, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:profile/wire.rs", "Field.turn_on", ForkPolicyReason::Plumbing, "the thread's profile, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:profile/wire.rs", "Field.unframed", ForkPolicyReason::Plumbing, "the thread's profile, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:profile/wire.rs", "Field.window", ForkPolicyReason::Plumbing, "the thread's profile, held only in the `[Fresh]` piece `FIELD` (profile/wire.rs): a check gets an empty one of its own, dropped with it, and a cold frame lays out on its own thread only"),
    ("gui:testing.rs", "VirtualDisplay.0", ForkPolicyReason::Plumbing, "the testing feature's scripted display, written by the render thread's presents and the scripted platform (`VirtualWindow`), threads no check runs on"),
    // The world switch itself.
    ("gui:engine.rs", "At::Cell.0", ForkPolicyReason::Mechanism, "a registry piece's live cell, reached only through the switch"),
    ("gui:engine.rs", "At::Shadow.0", ForkPolicyReason::Mechanism, "a registry piece's fork copy, reached only through the switch"),
    ("gui:engine.rs", "CancelFlag.0", ForkPolicyReason::Mechanism, "a fork's cancel, set by the thread that cancels it"),
    ("gui:engine.rs", "EngineKey.slot", ForkPolicyReason::Mechanism, "a piece's slot in the registry, set once as it is first used"),
    ("gui:engine.rs", "ForkPart.shadow", ForkPolicyReason::Mechanism, "a piece's copy in the open fork"),
    ("gui:engine.rs", "Held.state", ForkPolicyReason::Mechanism, "a held piece's state across the switch"),
    ("gui:engine.rs", "Held.value", ForkPolicyReason::Mechanism, "a held piece's value across the switch"),
    ("gui:engine.rs", "IdLeases.forks", ForkPolicyReason::Mechanism, "the ids each fork leased"),
    ("gui:engine.rs", "IdLeases.live", ForkPolicyReason::Mechanism, "the ids the live world leased"),
    ("gui:engine.rs", "SlabSlot.value", ForkPolicyReason::Mechanism, "a `ForkSlab` entry's value, logged by the switch"),
    ("gui:engine/log_key.rs", "LogCell.cell", ForkPolicyReason::Mechanism, "a logged piece's cell, written through the switch's log"),
    ("gui:engine/world_cell.rs", "WorldCell.cell", ForkPolicyReason::Mechanism, "the cell of one world: its type refuses another world's write"),
    ("gui:engine/world_cell.rs", "WorldRefCell.cell", ForkPolicyReason::Mechanism, "the cell of one world: its type refuses another world's write"),
    // A `[Shared]` piece's bookkeeping.
    ("gui:style.rs", "Chains.dead", ForkPolicyReason::Shared, "`CHAINS`, the interned decoration chains: links let go since the last sweep, which a fork never runs"),
    ("gui:style.rs", "Link.dead", ForkPolicyReason::Shared, "`CHAINS`, the interned decoration chains: a link's drop counts toward the table's next sweep"),
];

/// Whether `id` names a cell type.
fn is_cell(id: &str) -> bool {
    matches!(
        id,
        "Cell" | "RefCell" | "OnceCell" | "UnsafeCell" | "Mutex" | "RwLock" | "OnceLock" | "LazyCell" | "LazyLock"
    ) || (id.starts_with("Atomic") && id.len() > "Atomic".len())
}

/// A crate's type aliases and imports, by file (`crate:file`): the aliases
/// each file declares, by name, and the names its `use`s bring in.
#[derive(Default)]
struct Aliases {
    declared: Map<String, Map<String, Vec<syn::Type>>>,
    /// By file: each name a `use` brings in, with the files of the module
    /// it names (none known: a relative or outside path, any file of the
    /// crate).
    imported: Map<String, Map<String, Option<Vec<String>>>>,
}

impl Aliases {
    /// The aliases a name means in `file`: one bare name, those `file`
    /// declares, else, if `file` imports it, those of that name its module's
    /// file declares; a path (`crate::x::Name`), those the crate declares by
    /// that name. Each with the file it is declared in, where its own names
    /// are read.
    fn resolve(&self, file: &str, name: &str, bare: bool) -> Vec<(String, syn::Type)> {
        let krate = file.split(':').next().unwrap_or_default();
        let of = |f: &String| -> Vec<(String, syn::Type)> {
            self.declared
                .get(f)
                .and_then(|d| d.get(name))
                .into_iter()
                .flatten()
                .map(|t| (f.clone(), t.clone()))
                .collect()
        };
        if bare {
            let here = of(&file.to_owned());
            if !here.is_empty() {
                return here;
            }
            match self.imported.get(file).and_then(|i| i.get(name)) {
                None => return Vec::new(),
                Some(Some(files)) => return files.iter().flat_map(of).collect(),
                Some(None) => {}
            }
        }
        self.declared
            .keys()
            .filter(|f| f.split(':').next() == Some(krate))
            .flat_map(of)
            .collect()
    }
}

/// The files a module path from the crate root may be in (`a::b`:
/// `a/b.rs`, `a/b/mod.rs`; the root: `lib.rs`).
fn module_files(krate: &str, path: &[String]) -> Vec<String> {
    if path.is_empty() {
        return vec![format!("{krate}:lib.rs")];
    }
    let p = path.join("/");
    vec![format!("{krate}:{p}.rs"), format!("{krate}:{p}/mod.rs")]
}

/// Whether `ty`, written in `file`, holds a cell, aliases followed.
fn holds_cell(ty: &syn::Type, file: &str, aliases: &Aliases) -> bool {
    struct Find<'a> {
        aliases: &'a Aliases,
        file: String,
        seen: BTreeSet<(String, String)>,
        found: bool,
    }
    impl<'v> Visit<'v> for Find<'_> {
        fn visit_path(&mut self, p: &'v syn::Path) {
            if p.segments.iter().any(|s| is_cell(&s.ident.to_string())) {
                self.found = true;
            }
            if let Some(last) = p.segments.last() {
                let name = last.ident.to_string();
                let bare = p.segments.len() == 1 && p.leading_colon.is_none();
                for (at, t) in self.aliases.resolve(&self.file, &name, bare) {
                    if self.seen.insert((at.clone(), name.clone())) {
                        let back = std::mem::replace(&mut self.file, at);
                        self.visit_type(&t);
                        self.file = back;
                    }
                }
            }
            syn::visit::visit_path(self, p);
        }
    }
    let mut f = Find {
        aliases,
        file: file.to_owned(),
        seen: BTreeSet::new(),
        found: false,
    };
    f.visit_type(ty);
    f.found
}

/// The names a `use` tree brings in (the last ident, or its rename), each
/// with its module's path from the crate root when the tree starts at
/// `crate` (else `None`: any file of the crate may declare it).
fn use_names(tree: &syn::UseTree, path: &mut Vec<String>, out: &mut Map<String, Option<Vec<String>>>) {
    let module =
        || (path.first().map(String::as_str) == Some("crate")).then(|| path.get(1..).unwrap_or_default().to_vec());
    match tree {
        syn::UseTree::Path(p) => {
            path.push(p.ident.to_string());
            use_names(&p.tree, path, out);
            path.pop();
        }
        syn::UseTree::Name(n) => {
            out.insert(n.ident.to_string(), module());
        }
        syn::UseTree::Rename(r) => {
            out.insert(r.rename.to_string(), module());
        }
        syn::UseTree::Glob(_) => {}
        syn::UseTree::Group(g) => g.items.iter().for_each(|t| use_names(t, path, out)),
    }
}

/// Whether `attrs` mark a test item (`#[cfg(test)]`, `#[test]`).
fn is_test(attrs: &[syn::Attribute]) -> bool {
    sources::is_test(attrs) || attrs.iter().any(|a| a.path().is_ident("test"))
}

/// The items a macro invocation declares, when its body parses as items.
fn macro_items(m: &syn::Macro) -> Option<syn::File> {
    syn::parse2::<syn::File>(m.tokens.clone()).ok()
}

/// One file's type aliases and imports ([`Aliases`]).
#[derive(Default)]
struct CollectAliases {
    declared: Map<String, Vec<syn::Type>>,
    imported: Map<String, Option<Vec<String>>>,
}

impl<'v> Visit<'v> for CollectAliases {
    fn visit_item_use(&mut self, u: &'v syn::ItemUse) {
        if !is_test(&u.attrs) {
            use_names(&u.tree, &mut Vec::new(), &mut self.imported);
        }
    }
    fn visit_item_mod(&mut self, m: &'v syn::ItemMod) {
        if !is_test(&m.attrs) {
            syn::visit::visit_item_mod(self, m);
        }
    }
    fn visit_item_fn(&mut self, f: &'v syn::ItemFn) {
        if !is_test(&f.attrs) {
            syn::visit::visit_item_fn(self, f);
        }
    }
    fn visit_item_type(&mut self, t: &'v syn::ItemType) {
        if !is_test(&t.attrs) {
            self.declared
                .entry(t.ident.to_string())
                .or_default()
                .push((*t.ty).clone());
        }
    }
    fn visit_macro(&mut self, m: &'v syn::Macro) {
        if let Some(f) = macro_items(m) {
            self.visit_file(&f);
        }
    }
}

/// The fields of one file holding a cell: `Type.field`,
/// `Enum::Variant.field` (an unnamed one by its index).
struct Hits<'a> {
    aliases: &'a Aliases,
    file: &'a str,
    hits: Vec<String>,
}

impl Hits<'_> {
    fn fields(&mut self, owner: &str, fields: &syn::Fields) {
        for (i, f) in fields.iter().enumerate() {
            if is_test(&f.attrs) || !holds_cell(&f.ty, self.file, self.aliases) {
                continue;
            }
            let name = f.ident.as_ref().map_or_else(|| i.to_string(), ToString::to_string);
            self.hits.push(format!("{owner}.{name}"));
        }
    }
}

impl<'v> Visit<'v> for Hits<'_> {
    fn visit_item_mod(&mut self, m: &'v syn::ItemMod) {
        if !is_test(&m.attrs) {
            syn::visit::visit_item_mod(self, m);
        }
    }
    fn visit_item_fn(&mut self, f: &'v syn::ItemFn) {
        if !is_test(&f.attrs) {
            syn::visit::visit_item_fn(self, f);
        }
    }
    fn visit_item_impl(&mut self, i: &'v syn::ItemImpl) {
        if !is_test(&i.attrs) {
            syn::visit::visit_item_impl(self, i);
        }
    }
    fn visit_item_struct(&mut self, s: &'v syn::ItemStruct) {
        if !is_test(&s.attrs) {
            self.fields(&s.ident.to_string(), &s.fields);
            syn::visit::visit_item_struct(self, s);
        }
    }
    fn visit_item_enum(&mut self, e: &'v syn::ItemEnum) {
        if !is_test(&e.attrs) {
            for v in &e.variants {
                if !is_test(&v.attrs) {
                    self.fields(&format!("{}::{}", e.ident, v.ident), &v.fields);
                }
            }
            syn::visit::visit_item_enum(self, e);
        }
    }
    fn visit_macro(&mut self, m: &'v syn::Macro) {
        if let Some(f) = macro_items(m) {
            self.visit_file(&f);
        }
    }
}

/// Every hit in `files` (`crate:file`, parsed): `(crate:file, item)`.
/// Aliases are a crate's, from every file of it.
fn hits(files: &[(String, syn::File)]) -> BTreeSet<(String, String)> {
    let mut aliases = Aliases::default();
    for (name, file) in files {
        let mut c = CollectAliases::default();
        c.visit_file(file);
        let krate = name.split(':').next().unwrap_or_default();
        let imported = c
            .imported
            .into_iter()
            .map(|(n, m)| (n, m.map(|m| module_files(krate, &m))))
            .collect();
        aliases.declared.insert(name.clone(), c.declared);
        aliases.imported.insert(name.clone(), imported);
    }
    let mut all = BTreeSet::new();
    for (name, file) in files {
        let mut h = Hits {
            aliases: &aliases,
            file: name,
            hits: Vec::new(),
        };
        h.visit_file(file);
        all.extend(h.hits.into_iter().map(|i| (name.clone(), i)));
    }
    all
}

/// What is wrong with `found` against `listed`, each a line.
fn audit(found: &BTreeSet<(String, String)>, listed: &[(&str, &str, ForkPolicyReason, &str)]) -> Vec<String> {
    let mut problems = Vec::new();
    for (file, item) in found {
        if !listed.iter().any(|(f, i, ..)| f == file && i == item) {
            problems.push(format!(
                "{file}: `{item}` holds a cell: keep state that differs by world in a registry piece or a \
                 `WorldCell`/`WorldRefCell` (review r18, decision 2); else list it in FIELDS (Immutable, \
                 Plumbing, Mechanism) with why"
            ));
        }
    }
    for (file, item, why, reason) in listed {
        if !found.iter().any(|(f, i)| f == file && i == item) {
            problems.push(format!("{file}: `{item}` holds no cell any more: take it off FIELDS"));
        }
        if reason.is_empty() {
            problems.push(format!("{file}: `{item}` has no reason"));
        }
        if *why == ForkPolicyReason::Mechanism && !MECHANISM_FILES.contains(file) {
            problems.push(format!(
                "{file}: `{item}` is listed as the world switch's, outside its files ({MECHANISM_FILES:?})"
            ));
        }
    }
    problems
}

/// No field of the three crates holds a cell but those listed with why.
#[test]
fn no_field_holds_a_cell_a_check_could_write_live() {
    let problems = audit(&hits(&sources::parsed()), FIELDS);
    assert!(
        problems.is_empty(),
        "cell fields (ADR-0034, S7):\n  {}",
        problems.join("\n  ")
    );
}

/// The blind spots of the text lint it replaced (review r18, decision 3),
/// each caught: a cell behind a type alias (and an alias of an alias), a
/// tuple enum variant, a named one, a primitives type, `Rc<..Cell..>`, a
/// struct a macro declares, an atomic. Not caught: a world's cell, a test
/// item, plain data. A listed field gone and a Mechanism entry outside the
/// switch's files are caught.
#[test]
fn the_field_lint_sees_through_aliases_variants_and_crates() {
    let gui = r"
        type Marks = Rc<RefCell<Vec<u32>>>;
        type Again = Marks;
        struct Tree { marks: Marks, again: Option<Again>, own: crate::engine::WorldRefCell<Vec<u8>> }
        enum Slot { Empty, Held(u32, std::cell::Cell<bool>), Named { at: Arc<AtomicU64> } }
        some_macro! { struct Made { inside: Cell<u8> } }
        struct Plain { at: (f32, f32), map: Map<u64, Vec<u8>> }
        #[cfg(test)]
        struct Probe { seen: Cell<u8> }
        struct Root(Rc<Life>, Cell<bool>);
    ";
    let primitives = r"
        struct State { stop: Cell<Option<usize>>, pending: RefCell<Vec<u8>> }
    ";
    // An alias another file declares, imported; one of a name another
    // module uses for a plain struct, not followed there.
    let cells = "pub type Hidden = Rc<Cell<u8>>;\npub type Shadow<T> = Rc<RefCell<T>>;\n";
    let style = "pub struct Shadow { x: f32 }\n";
    let uses = "use crate::cells::Hidden;\nuse crate::style::Shadow;\nstruct Uses { h: Hidden, s: Shadow }\n";
    let files = vec![
        ("gui:fixture.rs".to_owned(), syn::parse_file(gui).expect("parses")),
        ("gui:cells.rs".to_owned(), syn::parse_file(cells).expect("parses")),
        ("gui:style.rs".to_owned(), syn::parse_file(style).expect("parses")),
        ("gui:uses.rs".to_owned(), syn::parse_file(uses).expect("parses")),
        (
            "primitives:roving.rs".to_owned(),
            syn::parse_file(primitives).expect("parses"),
        ),
    ];
    let found: BTreeSet<String> = hits(&files).into_iter().map(|(f, i)| format!("{f} {i}")).collect();
    let want: BTreeSet<String> = [
        "gui:fixture.rs Tree.marks",
        "gui:fixture.rs Tree.again",
        "gui:fixture.rs Slot::Held.1",
        "gui:fixture.rs Slot::Named.at",
        "gui:fixture.rs Made.inside",
        "gui:fixture.rs Root.1",
        "gui:uses.rs Uses.h",
        "primitives:roving.rs State.stop",
        "primitives:roving.rs State.pending",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    assert_eq!(found, want);
    let listed = [
        ("gui:fixture.rs", "Tree.marks", ForkPolicyReason::Immutable, "a fixture"),
        (
            "gui:fixture.rs",
            "Gone.cell",
            ForkPolicyReason::Plumbing,
            "no longer there",
        ),
        (
            "gui:fixture.rs",
            "Root.1",
            ForkPolicyReason::Mechanism,
            "not the switch's",
        ),
    ];
    let found = hits(&files);
    let problems = audit(&found, &listed);
    for x in [
        "`Tree.again` holds a cell",
        "`State.stop` holds a cell",
        "`Gone.cell` holds no cell any more",
        "`Root.1` is listed as the world switch's",
    ] {
        assert!(problems.iter().any(|p| p.contains(x)), "missed {x:?}:\n{problems:#?}");
    }
    assert!(
        !problems.iter().any(|p| p.contains("`Tree.marks` holds")),
        "{problems:#?}"
    );
}
