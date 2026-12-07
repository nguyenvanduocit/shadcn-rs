Codex Astra r1 on wave C (a): FAIL, 7 IMPORTANT
1. arch: cold check loses effect-group membership and effect output clip (depends per chunk; zeros e.clip). scene.rs:298; gpu/frame.rs:671, 2074. Overlapping chunks in one 50% group vs separate groups → same depends, different pixels.
2. systemic: `shown` culling intersects ancestor+leaf clip rects in original coords then applies leaf offset only → visible chunk skipped, hides changed ancestor. paint.rs:2604, scene.rs:227.
3. systemic: program scroll inherits previous-generation wheel intent/reach: `committed` resets displacement but keeps `wheeled` + movement samples; send stamps them with new gen. compositor/scroll.rs:537, 486.
4. systemic: native momentum restarts canceled gesture (routing latch still accepts continuation after scroll_to). compositor/mod.rs:851, scroll.rs:397. Test uses tick only.
5. systemic: text_input(&field).track_scroll(&handle): layout publishes field's offset/gen, Holder::of picks handle first → two owners. interact.rs:1332, layout/place.rs:413.
6. systemic: edge-wheel accounting differs by route and axis (fresh outward wheel on lone list at end finds no target; UI latched vertical list counts horizontal step as intent, compositor rejects). compositor/mod.rs:994, interact.rs:2581, 2608.
7. systemic: apply_scroll still can scan whole frame via Stack::refresh after an unread frame-log change. interact.rs:1696, layer.rs:385. Test misses it.
OOS: wheel_at walks frame (interact.rs:2464).
