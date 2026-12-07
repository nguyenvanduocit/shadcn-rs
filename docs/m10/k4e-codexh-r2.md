# K4e round 2 — codexh

**FAIL.** The checker accepted a frame that exchanged two live IDs belonging to differently keyed layers. Other probes found identity transfers across component replacement, identity loss on partial reveal and a quadratic parking operation.

## 1. IMPORTANT · architectural · reordering keyed deferred children swaps their IDs, and the cold check accepts it

Two sibling deferred declarations contain text with explicit, distinct keys. Reverse their order. The text named x changes from n1.1 to the other layer's n2.1. In `cold_keyed_layers`, both Scenario frames returned successfully with `check_cold(true)` and GUI_COLD_CHECK=1. Only the independent before/after assertion failed: “both frames passed cold”, left n2.1, right n1.1. `reorder_keyed_layers` reproduces the same swap directly in layout.

At crates/gui/src/element.rs:925 the wrapper delegates its segment to its content only for component_key or place. An ordinary key falls through to the wrapper's absent Common and becomes Index. layout/patch.rs:1044 queues the layer with that segment. layout/write.rs:263 finds the old layer by that positional path. Both text nodes have identical kind and instance evidence. motion.rs:1789 uses the same segment function and therefore cannot distinguish these keys either. The direct motion consequence is inferred. The layout and cold failures were exercised. layout/identity.rs:339 and layout/mod.rs:1262 seed the cold build from the already-swapped assignments. A regression assertion must follow the declared key between frames independently of that map.

## 2. IMPORTANT · architectural · a replacement component takes its predecessor's descendant ID

`replaced_owner` replaces a keyed component with a different component at the same key. Both render a div containing text. With ordinary visible text (mode 2), the control gives the new child's ID as n4.1, distinct from n2.1. If the old text was hidden immediately before replacement (mode 0), the replacement gets **n2.1**. If each component renders its visible text in a deferred layer (mode 1), the replacement again gets **n2.1**. The round-one replacement test marked the component output root itself. Here both misidentified nodes are below that root.

component.rs:2787 marks the output root. The leaf has no instance in layout/identity.rs:51. At :139 a parked record is removed solely on path and leaf evidence, without comparing Holder::Parent with the new parent. In the deferred variant, layout/write.rs:263 independently matches the old layer and :284 calls renew_layer before :293 attaches the new anchor. A parent identity change needs to invalidate descendant correspondence across both boundaries. An ID retained by an accessibility client now names the replacement's text.

## 3. IMPORTANT · systemic · partial reveal discards the IDs below the still-hidden node

`show_ancestor_while_inner_stays_hidden` starts with outer div → inner div → visible text n3.1. Hide the outer div, show only the outer div, then show both. The text comes back as **n3.2**, expected n3.1. Unlike the round-one case, the inner subtree was still attached when the outer one first disappeared.

layout/identity.rs:146 distributes the outer subtree's descendant records into a flat adoption map. At :180 the inner div adopts its own entry with empty rest. Its hidden build calls untake at layout/patch.rs:181, so no text record goes back with it. settle_ids at layout/identity.rs:289 frees the text. The same gap affects panic recovery. In `panic_retry_hidden_ancestor`, a visible ancestor's width binding panics. Retry with that ancestor hidden and then reveal it. Its previously visible text returns as **n2.2**, expected n2.1. layout/write.rs:70 also reconstructs a flat adoption map. Neither repro replaces any node.

## 4. IMPORTANT · systemic · hiding a layer's declaring ancestor unmounts its content

`layer_in_hidden_ancestor` declares a deferred text child inside an ordinary div. Toggle only the div's display visible → none → visible. The same layer content returns as **n2.2**, expected n2.1. Round one toggled display on the layer root itself. Here the declaring subtree still exists in the input throughout.

layout/patch.rs:240 returns before walking the hidden ancestor's children. The ancestor parks its attached nodes, but a layer lives in a separate root. With no LayerTodo this pass, layout/write.rs:379–380 releases that root. The layer's lifetime needs to distinguish a parked declaration from a removed declaration.

## 5. IMPORTANT · systemic · parking N hidden siblings scans the parking map quadratically

At layout/identity.rs:244–253 every new parked leaf scans all previously parked roots looking for children it held. For N sibling leaves first built hidden, every comparison fails and the scan visits N(N−1)/2 entries. `wide_hidden` measured layout only, excluding element construction, on this host with the cached debug library: 500 leaves 25 ms, 1,000 leaves 63 ms, 2,000 leaves 266 ms, 4,000 leaves 758 ms. Timings are diagnostic and include other layout work. The scan count follows from the loop. An index from holder ID to parked roots would localize the search.

## Verification

The working-tree Cargo build stopped at mailbox.rs:210 (Boxes lacks Parts) and :553 (expected u64, found Gather). The probes linked the cached debug libgui-2744576e3e830daf.rlib built at 06:30. No production source changed. The cold probe used the public Scenario pipeline. The other identity probes used LayoutTree directly. These observations concern sibling reorder within one declaring parent and replacement of a declaring parent. They do not establish that keys should follow a move across unrelated parents.

<details><summary>Exact Rust fixture</summary>

```rust
use gui::{div,text,Element};
use gui::prelude::*;
use gui::layout::{LayoutTree, UiState};
use gui::motion::Motion;
use gui::text::TextSystem;
use gui::geometry::NodeId;

fn frame(tree: &mut LayoutTree, motion: &mut Motion, ts: &mut TextSystem, el: Element) -> Option<NodeId> {
    tree.layout(&el, 200., 100., &UiState::default(), motion, ts).nodes.iter().find(|n| n.name == Some("x")).map(|n| n.id)
}
fn display(shown: bool) -> Display { if shown {Display::Block} else {Display::None} }
#[test]
fn show_ancestor_while_inner_stays_hidden() {
 let (mut t,mut m,mut ts)=(LayoutTree::new(),Motion::default(),TextSystem::new());
 let el=|a,b| div().child(div().display(display(a)).child(div().display(display(b)).child(text("x").named("x")))).into_element();
 let id=frame(&mut t,&mut m,&mut ts,el(true,true)).unwrap();
 frame(&mut t,&mut m,&mut ts,el(false,false));
 frame(&mut t,&mut m,&mut ts,el(true,false));
 assert_eq!(frame(&mut t,&mut m,&mut ts,el(true,true)),Some(id));
}
#[test]
fn layer_in_hidden_ancestor() {
 let (mut t,mut m,mut ts)=(LayoutTree::new(),Motion::default(),TextSystem::new());
 let el=|a| div().child(div().display(display(a)).child(gui::deferred(gui::Positioning::At{x:0.,y:0.},text("x").named("x")))).into_element();
 let id=frame(&mut t,&mut m,&mut ts,el(true)).unwrap();
 frame(&mut t,&mut m,&mut ts,el(false));
 assert_eq!(frame(&mut t,&mut m,&mut ts,el(true)),Some(id));
}
#[test]
fn replaced_owner() {
 for mode in 0..3 {
 let stage=gui::reactive::Signal::new(0);
 let content=move || { let x=text("x").named("x").display(display(stage.get()!=1));
 if mode==1 {div().child(gui::deferred(gui::Positioning::At{x:0.,y:0.},x)).into_element()} else {div().child(x).into_element()} };
 let scope=gui::Scope::new(); let root=scope.run(|| gui::Root::new(move || {
 let c=if stage.get()<2 {gui::component((),move |_| content)} else {gui::component((),move |_| content)};
 div().child(c.key(99u64)).into_element()
 }));
 let (mut t,mut m,mut ts)=(LayoutTree::new(),Motion::default(),TextSystem::new());
 let id=frame(&mut t,&mut m,&mut ts,root.resolve()).unwrap();
 if mode==0 {stage.set(1); frame(&mut t,&mut m,&mut ts,root.resolve());}
 stage.set(2);
 let after=frame(&mut t,&mut m,&mut ts,root.resolve());
 eprintln!("mode {mode} old {id:?} new {after:?}");
 }
}
#[test]
fn reorder_keyed_layers() {
 let (mut t,mut m,mut ts)=(LayoutTree::new(),Motion::default(),TextSystem::new());
 let el=|flip| {
 let a=gui::deferred(gui::Positioning::At{x:0.,y:0.},text("a").key(1).named("x"));
 let b=gui::deferred(gui::Positioning::At{x:0.,y:0.},text("b").key(2));
 if flip {div().child(b).child(a).into_element()} else {div().child(a).child(b).into_element()} };
 let id=frame(&mut t,&mut m,&mut ts,el(false)).unwrap();
 assert_eq!(frame(&mut t,&mut m,&mut ts,el(true)),Some(id));
}
#[test]
fn cold_keyed_layers() {
 let flip=gui::reactive::Signal::new(false);
 let mut s=gui::app::Scenario::measuring(move || {
 let a=gui::deferred(gui::Positioning::At{x:0.,y:0.},text("a").key(1).named("x"));
 let b=gui::deferred(gui::Positioning::At{x:20.,y:0.},text("b").key(2));
 if flip.get() {div().child(b).child(a).into_element()} else {div().child(a).child(b).into_element()} },200,100,1.).unwrap();
 s.check_cold(true);
 s.frame("before").unwrap();
 let id=s.last().nodes.iter().find(|n| n.name==Some("x")).unwrap().id;
 flip.set(true);
 s.frame("after").unwrap();
 let after=s.last().nodes.iter().find(|n| n.name==Some("x")).unwrap().id;
 assert_eq!(after,id,"both frames passed cold");
}
#[test]
fn panic_retry_hidden_ancestor() {
 let (mut t,mut m,mut ts)=(LayoutTree::new(),Motion::default(),TextSystem::new());
 let el=|shown,boom| div().child(div().display(display(shown)).width(move || {if boom {panic!("binding")}; 4.}).child(text("x").named("x"))).into_element();
 let id=frame(&mut t,&mut m,&mut ts,el(true,false)).unwrap();
 assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(||frame(&mut t,&mut m,&mut ts,el(true,true)))).is_err());
 frame(&mut t,&mut m,&mut ts,el(false,false));
 assert_eq!(frame(&mut t,&mut m,&mut ts,el(true,false)),Some(id));
}
#[test]
fn wide_hidden() {
 for count in [500,1000,2000,4000] {
 let (mut t,mut m,mut ts)=(LayoutTree::new(),Motion::default(),TextSystem::new());
 let mut el=div();
 for key in 0..count {el=el.child(div().key(key).display(Display::None));}
 let el=el.into_element();
 let start=std::time::Instant::now(); frame(&mut t,&mut m,&mut ts,el); eprintln!("{count}: {:?}",start.elapsed());
 }
}
```
</details>

Verdict: **FAIL**

