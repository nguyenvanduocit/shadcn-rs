# Thread render, nhịp frame và layout song song

Ngày: 2026-11-21. Phạm vi: ba phần còn để ngỏ trong `docs/research-2026-11-21.md` (mục 6.7 điểm 14, mục 8.2, mục
8.5): một thread render riêng, lấy mẫu theo thời điểm hiển thị, và layout song song trên cây giữ lại. Mọi đường dẫn
là tương đối so với gốc repo. Code nguồn tham chiếu nằm trong `references/` (đã clone thêm `references/winit`, HEAD
f0abec9, 2026-11-13).

## 0. Tóm tắt quyết định

1. **Ba thread cố định, không phải hai:**
   - **Platform thread** (main thread, bắt buộc trên macOS): winit, adapter AccessKit, IME, con trỏ chuột. Chỉ nhận
     sự kiện hệ điều hành và chuyển tiếp. Không chạy code của component.
   - **UI thread:** reactive, component, layout, ghi paint chunk, dựng cây a11y, hit test cho click và hover.
   - **Render thread:** sở hữu `wgpu::Device`/`Queue`/`Surface`, chunk đã giữ lại trên GPU, bản property tree đang
     hiển thị, atlas, đồng hồ frame. Tự chạy scroll (wheel, fling, bật nảy) và animation chỉ đụng transform/opacity.
   - Thêm hai pool: pool layout (rayon, UI thread dùng trong lúc layout) và pool raster (glyph, shape, ảnh) do render
     thread dùng.
   - Lý do tách platform khỏi UI: trên macOS mọi sự kiện, kể cả momentum của trackpad, chỉ đến ở main thread. Nếu
     main thread cũng chạy layout 30 ms thì wheel chờ 30 ms, có render thread hay không cũng vậy. Đây là điểm khác
     với kế hoạch hiện tại (mục 8.2 ghi "UI thread là main thread").
2. **Commit đồng bộ trong cùng một khoảng vsync, không pipeline:**
   - Render thread phát `BeginMainFrame` cho frame N kèm thời điểm hiển thị dự đoán.
   - UI thread dựng frame N rồi chuyển quyền sở hữu một `Commit` (giá trị `Send`, phần lớn là `Arc`) qua channel.
   - Render thread chờ commit đến hạn chót (deadline) của frame N, áp dụng, vẽ, present. Độ trễ vẫn là 1 frame như hiện
     nay. Trễ hạn thì vẽ một frame chỉ-compositor (scroll, animation chạy tiếp), commit được vẽ ở frame sau. Đây là
     "high latency mode" của Chromium.
   - Không có pending tree: mình không raster tile, nên commit vào thẳng cây đang hiển thị, như chế độ một thread của
     cc.
3. **Thời gian của một frame là thời điểm nó lên màn hình (dự đoán),** không phải lúc bắt đầu dựng:
   - `clock::frame_time()` của UI, animation của compositor, và việc lấy mẫu lại input đều dùng cùng một giá trị.
   - Nguồn vsync theo từng nền tảng ở mục 2. Cách dùng chung cho mọi nền tảng: lấy lúc `get_current_texture` trả về
     (với latency 1) làm nhịp, rồi hiệu chỉnh bằng nguồn tốt hơn ở nền tảng có nguồn đó.
4. **Layout song song theo "đảo" (island):**
   - Một đảo là một ranh giới layout: kích thước chỉ do ràng buộc từ cha quyết định (quy tắc Flutter), có containment
     layout (là containing block cho phần tử absolute bên trong, cha không đọc baseline của nó).
   - Mỗi đảo có arena node riêng (`Vec`). Đảo cha giữ một "stub" cho đảo con: kích thước đảo con suy được từ input
     của nó, nên đảo cha không bao giờ chạm node của đảo con.
   - Các đảo bẩn được layout theo đợt (wave), từ nông đến sâu. Trong một đợt, `par_iter_mut` trên `Vec` các đảo cho
     mỗi job một `&mut Island` riêng. Toàn bộ là Rust an toàn: không lock, không atomic theo node, không `unsafe`.
   - Mức thứ hai (cho đảo lớn khi layout lạnh): đề xuất upstream cho Taffy một hook xử lý theo lô (batch) các lần
     layout con, cộng arena trong đảo xếp theo pre-order để `split_at_mut` chia cây con thành các slice rời nhau.

---

## 1. Thread render

### 1.1 Hiện trạng

- `crates/gui/src/window.rs`: mọi thứ chạy trên main thread của winit.
  - `RedrawRequested` gọi `redraw` → `app.draw(renderer, ..)` → layout, ghi scene, `renderer.render`, present.
  - Sau đó `follow_ime` và `tell_access` (`window.rs:271-275`).
  - Animation được lên lịch bằng `ControlFlow::WaitUntil(now + 16 ms)` (`window.rs:25`, `:300-307`), không theo vsync.
- `crates/gui/src/app.rs`:
  - `Pipeline::input` layout lại trước khi định tuyến input nếu có signal đã ghi (`refresh`, `app.rs:234-249`). Nhờ
    vậy hit test luôn thấy cây mới nhất.
  - Wheel ghi offset rồi đánh dấu `stale`, nên scroll đi qua layout (`app.rs:206-211`, `interact.rs:397-435`).
  - `clock::begin_frame()` cố định thời gian frame là "lúc bắt đầu dựng" (`clock.rs:60`, gọi ở `app.rs:331`).
- `crates/gui/src/gpu/mod.rs`:
  - `PresentMode::AutoVsync`, `desired_maximum_frame_latency: 2` (`gpu/mod.rs:232-233`).
  - Thời gian chờ ở `get_current_texture` được đo riêng thành `waited` (`gpu/mod.rs:433-449`).
- `crates/gui/src/scene.rs`: `Scene` là `Vec<Item>` dựng lại mỗi frame. `Item::Glyph` mang `cosmic_text::CacheKey`,
  và raster glyph cần `&mut TextSystem` (`Renderer::render(&Scene, &mut TextSystem)`). Đây là chỗ dính chặt nhất
  giữa renderer và UI thread hiện nay.
- Hit test (`interact.rs:93-99`) dò `frame.nodes` có bounds đã cộng sẵn scroll offset.

### 1.2 Các hệ thống tham chiếu

| Hệ thống | Cách chia | Commit | Thread compositor tự làm gì | Nguồn |
| --- | --- | --- | --- | --- |
| Chromium cc | Main (Blink) và compositor (impl) | "commit is done by blocking the main thread and copying data over"; `ProxyMain` gửi `NotifyReadyToCommit` đồng bộ, chặn bằng mutex | Scroll, animation transform/opacity, GIF; "the active tree can be updated with animations and scrolling to still be responsive" trong khi pending tree đang raster | `docs/how_cc_works.md` (chromium.googlesource.com) |
| Chromium cc, pending tree | Commit → pending tree → activation → active tree | Pending tree tồn tại vì raster tile phải xong trước khi hiện; "Single-threaded versions of cc do not have a pending tree and commit directly to the active tree" | — | như trên |
| Chromium cc, scheduler | `BeginFrame` mang thời gian animation và scroll delta; main chậm thì "Scheduler may draw without waiting for a commit" (high latency mode) | — | — | như trên |
| Android | UI thread ghi DisplayList vào RenderNode; RenderThread sở hữu GPU | UI gọi `postAndWait()` và chờ; RenderThread chạy `syncFrameState` rồi `unblockUiThread()` trước khi vẽ (chỉ chờ tới hết vẽ khi thiếu chỗ cache texture) | Animator trên `CanvasProperty` (ripple) do RenderThread chạy; API này `@hide` | `frameworks/base/libs/hwui/renderthread/DrawFrameTask.cpp:82-86`, `:105`, `:124-141`, `:159-160`, `:219-221`; `RenderNodeAnimator.java:34-35`, `:80-85` |
| Core Animation | App commit cây layer theo `CATransaction`; render tree riêng chạy animation | Cây layer được gửi đi khi transaction commit | "Objects in the render tree perform the actual animations and are private to Core Animation". Render server là tiến trình riêng: chỉ có trong WWDC14 session 419, tài liệu viết của Apple không nói | Core Animation Programming Guide, "Layer Trees Reflect Different Aspects of the Animation State"; WWDC14 419 |
| Ladybird | Host (main) + Render thread sở hữu render state + Paint thread + đồng hồ render | Host đưa job cho render owner; chỉ đợi bằng một token đặc biệt (`ScriptForcedRead`, `TaskBoundary`) | Đồng hồ render "fork" render state để tick animation, hover và hit test với scroll offset của compositor | `references/ladybird/Libraries/LibWeb/Rust/src/render_state.rs:7-12`, `render_state/clock.rs:7-26`, `render_state/clock/hover.rs:7-13`, `render_state/wait.rs:7-25`, `stage_thread.rs:7-19` |
| Bevy | Pipelined: frame N render trong khi N+1 mô phỏng | Cả `RenderApp` được gửi qua channel | — | `references/bevy/crates/bevy_render/src/pipelined_rendering.rs:99-107` |
| GPUI | Một thread; macOS 14+ dùng `CAMetalDisplayLink` cấp drawable cho mỗi frame | — | — | `references/zed/crates/gpui_apple/src/display_link.rs`, `gpui_macos/src/window.rs:648-651`, `:3515-3570` |

Bài học:

- **Chromium chặn main thread trong lúc commit vì nó copy.** Rust chuyển được quyền sở hữu: `Commit` là một giá trị
  được move qua channel, giá O(1). UI thread không phải chờ render thread làm gì.
- **Pending tree chỉ cần khi có bước raster tốn thời gian giữa commit và hiển thị.** Mình vẽ instance trực tiếp; việc
  raster glyph mới chạy trước lần vẽ đầu tiên của chunk, trong cùng frame. Nên bỏ pending tree.
- **Ladybird dùng kiểu (type) để giới hạn lúc nào host được đợi** (`ScriptForcedRead`, `LockstepProof`,
  `TaskBoundary` đều `!Send`, không `Clone`). Mình lấy ý này: chỉ có vài kiểu token cho phép UI thread chặn chờ render
  thread (resize, chụp ảnh devtools, đọc ngược trong test).
- **Ladybird dùng `unsafe` cho hàng đợi job** (`stage_thread.rs:22-31`, `AtomicPtr`, `UnsafeCell`) và cho cột của pass
  layout (`layout/pass_column.rs:61-65`). Mình không cần: channel của std và `Arc` đủ, vì commit là dữ liệu bất biến.
- **Bevy pipelined thêm 1 frame latency** (frame N+1 mô phỏng song song với N đang render). Mục 8.5 đã bác bỏ, giữ
  nguyên. Thiết kế dưới đây không pipeline: UI và render làm cùng một frame N, lần lượt, trong cùng khoảng vsync.

### 1.3 Thiết kế đích: các thread

```text
                 sự kiện OS (winit)                        vsync / acquire
  ┌──────────────────┐  Input+Arc<Presented>  ┌───────────┐  BeginMainFrame  ┌─────────────────┐
  │ Platform (main)  │ ─────────────────────▶ │ UI thread │ ◀─────────────── │  Render thread  │
  │ winit, AccessKit │ ◀──── AccessUpdate ─── │ reactive  │ ───── Commit ──▶ │ wgpu, property  │
  │ IME, cursor      │       ImeArea, Cursor  │ layout    │                  │ tree, scroll,   │
  │                  │ ── ScrollInput ───────────────────────────────────▶   │ animation, atlas│
  └──────────────────┘ ◀──────────── Arc<Presented> (đọc, không chặn) ────── └─────────────────┘
                                         │ rayon (layout pool)                    │ raster pool
```

| Thread | Sở hữu | Không bao giờ làm |
| --- | --- | --- |
| Platform (main) | `EventLoop`, `Arc<Window>`, `accesskit_winit::Adapter`, trạng thái IME đã báo cho OS | Chạy component, layout, chạm GPU. Chặn quá ngân sách resize |
| UI | Runtime reactive (`thread_local`, `!Send`), cây node giữ lại, property tree bản "main", `Arc<Chunk>` của mọi chunk, `TextSystem` (shape) | Chạm `wgpu`. Chờ render thread ngoài các token cho phép |
| Render | `Device`, `Queue`, `Surface`, buffer instance và free list, property tree bản "active", scroll offset đang hiển thị, animation compositor, atlas, canvas bền vững, damage | Đọc signal. Chờ UI quá deadline |
| Layout pool | Không gì lâu dài; mỗi job mượn `&mut Island` | Đọc signal (kiểu không cho phép, xem 3.6) |
| Raster pool | Bản sao `Arc` dữ liệu font, `ScaleContext` riêng mỗi thread | Ghi atlas (chỉ render thread ghi) |

Ghi chú:

- `winit::Window` là `Send + Sync`. `request_redraw`, `set_ime_cursor_area`, `set_cursor` gọi được từ thread khác;
  trên macOS winit tự chuyển sang main (`references/winit/winit-appkit/src/window.rs:131-132`, `maybe_wait_on_main`).
  Nhưng để thứ tự rõ ràng, UI gửi các yêu cầu đó qua `EventLoopProxy` cho platform thread.
- `pre_present_notify` (Wayland) gọi từ render thread ngay trước `present`; bản Wayland chỉ khoá `Mutex` trạng thái
  cửa sổ (`winit-0.30.13/src/platform_impl/linux/wayland/window/mod.rs:301-303`).
- Surface được tạo ở platform thread (cần `Window`), rồi `wgpu::Surface<'static>` được move sang render thread.
- Glyph: UI chỉ ghi khoá glyph (font id + glyph id + cỡ + vị trí phần lẻ) vào chunk. Render thread tự raster các glyph
  thiếu, trên raster pool, từ `Arc` dữ liệu font (fontique `Blob` là `Arc`, `Send`). Như vậy `Renderer::render` thôi
  cần `&mut TextSystem`.

### 1.4 Thông điệp và cấu trúc dữ liệu

Mọi kiểu dưới đây là `Send`. Dữ liệu lớn nằm sau `Arc` và bất biến sau khi ghi.

```rust
// UI → Render: đúng một Commit cho mỗi MainFrameToken.
pub struct Commit {
    seq: CommitSeq,
    answers: FrameSeq,                    // BeginMainFrame mà commit này trả lời
    viewport: Viewport,                   // kích thước vật lý, scale
    chunks: Vec<ChunkOp>,                 // Insert(ChunkId, Arc<Chunk>) | Replace | Remove
    order: Option<Arc<[ChunkId]>>,        // thứ tự vẽ, chỉ khi đổi
    props: PropertyDelta,                 // entry bẩn của transform/clip/effect/scroll, entry bị xoá
    scroll: Vec<ScrollSync>,              // xác nhận delta đã áp, hoặc đặt offset theo chương trình (có generation)
    animations: Vec<AnimOp>,              // Start(AnimSpec) | Cancel(AnimId) | Retarget
    resources: Vec<ResourceOp>,           // ảnh Arc<ImageData>, shape cần raster, font mới
    wheel_regions: Option<Arc<[WheelRegion]>>, // vùng có handler wheel: render phải hỏi UI
}

pub struct Chunk {                        // bất biến; UI giữ một Arc, render giữ một Arc
    state: PropState,                     // (transform_id, clip_id, effect_id)
    bounds: Rect,                         // trong không gian của transform_id, gồm tầm với bóng/filter
    instances: Box<[Instance]>,           // #[repr(C)] + bytemuck::Pod
}

// Render → UI
pub enum ToUi {
    BeginMainFrame(MainFrameToken),
    AnimationEvents(Vec<AnimEvent>),      // Started { id, at } | Finished { id }
    Lost(RenderError),                    // device lost: UI gửi lại toàn bộ (FullCommit) từ các Arc nó giữ
}

pub struct MainFrameToken {               // không Clone: một token, một commit
    frame: FrameSeq,
    present_at: Instant,                  // thời điểm hiển thị dự đoán: thời gian của frame
    deadline: Instant,                    // hạn chót để commit kịp frame này
    interval: Duration,
    scroll_deltas: Vec<(ScrollId, Vec2)>, // compositor đã scroll bao nhiêu từ commit trước
}

// Render → mọi thread: trạng thái đã hiển thị, đọc không chặn.
pub struct Presented {
    frame: FrameSeq,
    commit: CommitSeq,                    // commit nào đang trên màn hình
    shown_at: Instant,
    scroll: Arc<[Vec2]>,                  // theo slot ScrollId
    animated: Arc<[(PropId, PropValue)]>, // giá trị transform/opacity đang chạy trên compositor
}
// Công bố: Mutex<Arc<Presented>> (khoá chỉ để thay con trỏ) hoặc crate arc-swap.

// Platform → Render
pub enum ScrollInput {
    Wheel { at: Instant, point: Point, delta: Vec2, unit: Lines | Pixels, phase: TouchPhase, momentum: bool },
}
// Platform → UI
pub struct InputEvent { at: Instant, seen: Arc<Presented>, input: Input }
```

Vì sao thế này:

- **Delta thay cho snapshot toàn bộ.** Reactive cho biết chính xác chunk và entry property nào bẩn (mục 6.7 điểm 2
  của tài liệu chính), nên commit chỉ mang phần đổi. Upload GPU cũng cần đúng danh sách đó.
  - Phương án Ladybird (`cow_column.rs:7-21`) công bố snapshot cả cột với giá một lần tăng refcount, rồi copy chunk khi
    ghi. Hợp với Ladybird vì paint thread đọc lại cả frame. Render thread của mình không đọc lại cả frame; nó chỉ cần
    biết cái gì đổi. Không lấy.
- **`Arc<Chunk>` ở cả hai phía.** UI giữ để: chụp ảnh devtools, so sánh với dựng lạnh, gửi lại toàn bộ khi mất
  device. Render giữ để vẽ lại và tính damage (bounds cũ).
- **Hai bản property tree.** Bản main (UI) là nguồn sự thật cho mọi thứ trừ scroll offset và giá trị đang animate
  trên compositor. Bản active (render) nhận delta. Đây là "double buffer" thật sự, mỗi thread một bản, không có khoá.
- **Scroll offset là thuộc tính đồng bộ hai chiều** (ý `SyncedProperty` của cc, xem 2.6):
  - render giữ `active = base + delta_chưa_xác_nhận`;
  - `BeginMainFrame` mang delta ra UI; UI áp vào signal scroll (watcher, virtualization, sticky chạy theo);
  - `Commit.scroll` xác nhận phần delta đã áp, nên render trừ đúng phần đó, không áp hai lần;
  - đặt offset theo chương trình (`scroll_into_view`) mang `generation`; delta cũ hơn generation bị bỏ.
- **Token kiểu `MainFrameToken`** (không `Clone`, tiêu thụ khi commit) bảo đảm mỗi frame tối đa một commit, và UI
  không bao giờ có hai commit đang bay. Đó là back-pressure, không cần đếm bằng tay.

### 1.5 Scroll và hit test

- **Đường đi của wheel:**
  1. Platform thread nhận `MouseWheel`, gửi `ScrollInput` thẳng cho render thread.
  2. Render thread hit test các scroll node trên property tree active (rect của scroll container, transform, clip), áp
     offset, đánh dấu cần vẽ. Không cần UI.
  3. Nếu điểm rơi vào `WheelRegion` (node có handler wheel, Ctrl+wheel để zoom, slider bắt wheel), render chuyển sự
     kiện cho UI và chờ UI trả `ScrollBy` hoặc "đã xử lý". Đây là "non-fast scrollable region" của Chromium.
  4. Delta đến UI ở `BeginMainFrame` kế tiếp.
- **Fling và bật nảy:**
  - macOS tự sinh sự kiện momentum (phase), nên render chỉ áp chúng.
  - Wayland/X11 (libinput, `axis_stop`) và Windows qua winit không có quán tính. Render thread tự chạy fling, theo
    cùng đường cong với macOS, lấy mẫu ở `present_at`.
  - Wheel theo dòng (chuột có nấc) được làm mượt bằng animation scroll trên compositor.
- **Hit test cho click, hover, press (trên UI thread):**
  - Mỗi `InputEvent` mang `Arc<Presented>` mà platform thread đọc ngay lúc nhận sự kiện (giá một lần tăng refcount).
    UI map điểm qua transform tree của mình, nhưng dùng scroll offset và giá trị animate của `Presented` đó. Click
    trúng đúng thứ người dùng thấy lúc bấm, kể cả khi compositor vừa scroll.
  - Cây node dùng là bản mới nhất của UI (có thể mới hơn màn hình tối đa một commit), như trình duyệt.
  - Layout không còn cộng scroll offset vào bounds. Bounds nằm trong không gian của transform node; scroll là một
    phép tịnh tiến trong transform tree (mục 6.7 điểm 1).
- **Hover sau khi scroll:** con trỏ đứng yên mà nội dung chạy qua. Render báo trong `BeginMainFrame` rằng scroll đã đổi
  dưới con trỏ; UI hover lại (`rehover`, `app.rs:350`) với `Presented` mới. Ladybird làm hover ở đồng hồ render
  (`render_state/clock/hover.rs:7-13`); mình giữ hover ở UI vì hover chạy handler của component.
- **Virtualization:** compositor có thể scroll ra khỏi vùng đã render. Mỗi danh sách ảo render dư (overscan) ít nhất
  một viewport mỗi phía. UI dời cửa sổ ở frame kế. Nếu vẫn hụt, vùng trống hiện màu nền, như checkerboard của Chromium.
  Devtools đếm số frame bị hụt.

### 1.6 Animation trên compositor

- **Đủ điều kiện:** animation chỉ đụng giá trị thuộc phase Property (opacity, translate, scale, rotate) trên node có
  entry property riêng. Trong `crates/gui/src/motion.rs`:
  - `spin` (`:374`), `pulse` (`:392`), `caret_blink` (`:410`), `fade`, `zoom`, `slide_*`, `enter`/`exit` chạy trên
    compositor;
  - `accordion_down`/`accordion_up` (`:337`, `:356`) đổi chiều cao, nên chạy trên UI, lấy mẫu ở `present_at`.
- **`AnimSpec`** gồm keyframe, easing, thời lượng, số lần lặp, hướng, đích `(PropId, trường)`, và
  `start: Pending | At(Instant)`.
- **Thời điểm bắt đầu:** `Pending` cho tới frame đầu tiên animation được vẽ. Render báo `Started { at }` về UI (cách cc
  gửi start time về main), để `settles_at`, `rest()` và exit animation của UI tính đúng.
- **Kết thúc:** `Finished` về UI. Exit animation xong thì UI mới gỡ node.
- **Hệ quả lớn nhất:** spinner, caret nhấp nháy, toast trượt vào không đánh thức UI thread mỗi frame. Hiện nay đọc
  `clock::now()` là xin frame mới và chạy cả pipeline (`clock.rs:40-45`).
- **Reduced motion và `Scenario`:** đồng hồ kịch bản (`clock::script`) phải điều khiển cả đồng hồ của render thread.
  Ở chế độ test, render thread nhận `present_at` từ kịch bản thay vì vsync.

### 1.7 Dòng thời gian của một frame

Ví dụ ở 120 Hz (8,33 ms), latency 1.

```text
 V0                                      V1                                     V2
 │ render: vsync N, tính present_at=V1+ε │                                      │
 │  tick scroll/anim ở present_at        │                                      │
 │  gửi BeginMainFrame(N) nếu UI cần      │                                      │
 │ UI: áp scroll delta, lấy mẫu lại input ở present_at, timer, pre-flush,        │
 │     render component, layout (song song), ghi chunk, Commit ──┐               │
 │                                       deadline(N) ◀───────────┘               │
 │ render: áp commit, raster glyph thiếu, upload khoảng bẩn, vẽ damage, blit,     │
 │         pre_present_notify, present ─────────▶ hiện ở V1                       │
 │ UI: post-flush, a11y theo phần đổi → platform, vùng IME → platform             │
```

Quy tắc:

1. **Render thread là nhịp duy nhất.** Nó chỉ chạy khi có việc: animation compositor, scroll đang chạy, UI xin frame,
   hoặc commit đến. Không có việc thì không acquire, không submit.
2. **UI xin frame** (signal bẩn, timer, mailbox) bằng một cờ gửi render thread. Render trả `BeginMainFrame` ở vsync kế.
3. **Bắt đầu sớm khi có input:** nếu UI rảnh và deadline của frame kế còn đủ xa (ước tính từ thời gian UI các frame
   trước), UI dựng ngay khi input đến, không đợi `BeginMainFrame`. Render cấp token sớm. Độ trễ từ input tới màn hình:
   tối đa một chu kỳ chờ cộng một chu kỳ, như hiện nay.
4. **Deadline:** `deadline = vsync_kế − ước_tính_vẽ − biên`. Ước tính vẽ là phân vị 90 của thời gian vẽ GPU vài chục
   frame gần nhất. Commit đến muộn thì render vẽ frame chỉ-compositor rồi áp commit ở frame sau.
5. **Resize** là trường hợp duy nhất platform thread chặn chờ:
   - platform gửi `Resize` cho UI;
   - UI layout ở kích thước mới, commit kèm token `ResizeWait`;
   - render present ở kích thước mới rồi trả lời;
   - platform mới trả về từ handler.
   - Có hạn chờ (ví dụ 2 chu kỳ) để cửa sổ không bao giờ treo. Mục 1.10 nói về rủi ro trên macOS.

### 1.8 Bất biến

1. **Một token, một commit;** commit áp theo thứ tự `seq`.
2. **Commit ở trạng thái N là tất cả hoặc không:** render không bao giờ vẽ nửa commit (giống atomic của pending tree).
3. **Tăng dần bằng dựng lạnh:** sau mỗi commit, trạng thái active của render bằng trạng thái dựng lạnh từ toàn bộ
   `Arc<Chunk>` và property tree của UI. Debug build kiểm sau mỗi frame.
4. **Scroll không mất, không áp hai lần:**
   - sau mỗi commit, `active == base_UI + delta_chưa_xác_nhận`;
   - tổng delta từ input bằng tổng offset đã đổi, trừ phần bị kẹp.
5. **Hit test khớp màn hình:** với `Presented` mang theo sự kiện, điểm map ra cùng node như khi đọc lại pixel ở điểm
   đó (test bằng ID buffer, xem 1.9).
6. **Render không đọc signal, UI không chạm wgpu.** Bảo đảm bằng kiểu: handle reactive `!Send`, `wgpu::Device` chỉ
   nằm trong struct của render thread.
7. **Panic:** render panic thì channel đóng; UI báo lỗi và dựng render thread mới từ các `Arc` nó giữ (cùng đường với
   device lost). UI panic thì platform thread đóng cửa sổ có báo lỗi.
8. **Không có việc thì không chạy:** cả ba thread ngủ trên channel hoặc event loop, không vòng lặp chờ.

### 1.9 Kiểm thử

| Test | Cách làm |
| --- | --- |
| Commit tăng dần bằng dựng lạnh | Mỗi bước scenario: render headless áp delta và một render khác dựng từ `FullCommit`; so pixel và so bảng instance |
| Đồng bộ scroll | Property test có seed: luồng wheel ngẫu nhiên xen `scroll_into_view` ngẫu nhiên, commit trễ ngẫu nhiên; so với oracle một thread |
| Hit test khớp pixel | Render vẽ thêm một ID buffer (id node mỗi pixel) trong debug; click ngẫu nhiên trong lúc compositor scroll, so node hit test với ID tại pixel |
| Commit trễ | Đồng hồ giả; UI cố ý chậm hơn deadline; frame chỉ-compositor vẫn ra đúng nhịp, commit hiện ở frame sau, không frame nào vẽ nửa commit |
| Lập lịch có seed | Đồng hồ giả + thứ tự thông điệp ngẫu nhiên giữa ba thread (dispatcher test kiểu Zed `gpui/src/platform/test/dispatcher.rs`), tái hiện bằng `SEED` |
| Mất device | Inject `Lost`; UI gửi `FullCommit`; frame kế giống frame trước |
| Animation compositor | Đồng hồ kịch bản: giá trị ở `present_at` khớp đường cong; `Started`/`Finished` đến đúng frame |
| Ngủ khi rảnh | Sau khi ổn định, đếm số lần thức của mỗi thread trong 1 giây bằng 0 |
| Cấp phát | Đếm theo thread (mục 8.1 của tài liệu chính); frame chỉ-compositor không cấp phát ở UI |

### 1.10 Xung đột với kế hoạch và rủi ro

Xung đột:

- **Mục 8.2** ghi "UI thread là main thread". Đề xuất ở đây tách platform thread. Cần ADR mới.
- **Mục 6.7 điểm 14** ghi "hiện tại vẫn một thread". Đề xuất là làm render thread ngay. Lý do: commit, `Presented`,
  scroll đồng bộ đều là hình dạng dữ liệu cuối cùng; làm một thread trước rồi tách sau là "bản rẻ trước".
- **`Renderer::render(&Scene, &mut TextSystem)`** (`scene.rs`, `gpu/mod.rs:1178`) và **`WindowHandler::draw`**
  (`window.rs:68-70`) biến mất. `Pipeline::draw_with` thành "dựng commit"; `Scenario` chạy render headless trên thread
  riêng hoặc cùng thread ở chế độ test.
- **Scroll đi qua layout** (`app.rs:206-211`, bounds cộng offset trong `layout.rs`) đổi thành scroll là property.
- **`FRAME_INTERVAL` 16 ms** (`window.rs:25`) và `ControlFlow::WaitUntil` cho animation bị bỏ: nhịp đến từ render
  thread.

Rủi ro:

- **Resize trên macOS:** muốn khung hình mới hiện cùng lúc với khung cửa sổ mới thì phải present cùng
  `CATransaction` của main thread. wgpu-hal có đường `presentsWithTransaction` (commit, `waitUntilScheduled`, rồi
  `drawable.present()`, `wgpu-hal-30.0.2/src/metal/mod.rs:814-822`), nhưng không có API công khai để bật nó; bật bằng
  cách chạm `CAMetalLayer` cần `unsafe`. Present từ render thread lại gắn vào transaction của render thread, không phải
  của main. Hướng xử lý:
  - platform chặn chờ present (1.7 điểm 5) và đo xem có rung không;
  - nếu rung, đề xuất upstream cho wgpu một tuỳ chọn surface `present_with_transaction` và đường present từ main
    thread cho đúng frame resize.
  - GPUI tránh được vì nó vẽ trên main thread (`gpui_macos/src/window.rs:3510-3512`).
- **Accessibility:** adapter phải được cập nhật ở main. Cây a11y là `TreeUpdate` (`Send`) gửi qua proxy; thêm một bước
  chuyển, không thêm frame.
- **IME trên macOS** cần vùng caret khi OS hỏi. winit đẩy vùng trước (`set_ime_cursor_area`), nên vùng gửi sau mỗi
  frame là đủ; nếu caret đổi mà chưa commit, OS thấy vùng cũ trong tối đa 1 frame.
- **Ba thread thêm độ phức tạp** cho test và devtools. Bù lại bằng lập lịch có seed và đồng hồ giả ngay từ đầu.

---

## 2. Nhịp frame

### 2.1 Nguyên tắc

- **Thời gian của frame là thời điểm nó lên màn hình** (`present_at`). Mọi thứ dùng giá trị này:
  - animation của UI (`clock::frame_time`);
  - animation compositor;
  - fling;
  - mốc lấy mẫu lại input.
- Cùng ý với `targetTimestamp` của `CADisplayLink`, expected presentation time của `Choreographer`, và frame time trong
  `BeginFrameArgs` của Chromium (xem 2.6).
- Hiện tại `clock::begin_frame` lấy "lúc bắt đầu dựng" (`clock.rs:60-62`). Sai số bằng thời gian dựng cộng thời gian
  chờ vsync, và dao động theo tải, nên animation giật dù frame không rớt.
- `present_at = vsync_kế + (latency − 1) × chu_kỳ`, với latency 1 thì là vsync ngay sau khi vẽ xong. Nếu có phản hồi
  trình chiếu (presentation feedback), dùng nó để hiệu chỉnh pha và phát hiện rớt frame.

### 2.2 Nguồn vsync theo nền tảng

| Nền tảng | Nguồn nhịp tốt nhất | Thời điểm hiển thị | Phản hồi sau khi hiện | Mình dùng được trong Rust an toàn hôm nay? |
| --- | --- | --- | --- | --- |
| macOS 14+ | `NSView.displayLink(target:selector:)` → `CADisplayLink`; hoặc `CAMetalDisplayLink` cấp luôn drawable | `CADisplayLink.targetTimestamp` ("when the next frame displays"; tài liệu dặn dùng nó, không dùng `timestamp`); `CAMetalDisplayLink.Update.targetPresentationTimestamp` | `MTLDrawable.presentedTime` trong `addPresentedHandler` (0 nếu bị bỏ) | Không. Cần `define_class!`/`msg_send!` của objc2 (`unsafe`). winit chưa có (xem 2.3) |
| macOS < 14 | `CVDisplayLink` (đã deprecated) | Thời điểm output của callback | như trên | Không, cùng lý do |
| Windows | Waitable object của swap chain (`DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT`, mặc định latency 1, "wait ... before it begins rendering every frame"); Windows 11: `DCompositionWaitForCompositorClock` | Suy từ nhịp | `IDXGISwapChain::GetFrameStatistics` (`PresentCount`, `SyncQPCTime`), chỉ flip model | Có một phần: wgpu DX12 tự chờ waitable trong `get_current_texture` (`wgpu-hal/src/dx12/mod.rs:1340-1345`, `:1411`). Thống kê frame và clock DComp thì không |
| Wayland | `wl_surface.frame` ("a good time to start drawing"); Mesa ≥ 24.3 dùng `wp_fifo_v1` cho FIFO và tự giãn nhịp bằng `wp_commit_timing_v1` | `wp_presentation` cho `refresh` dự đoán | `wp_presentation_feedback.presented` (cờ `vsync`, `hw_clock`) | Có một phần: acquire của Vulkan FIFO bị chặn theo nhịp; frame callback qua `pre_present_notify` của winit. Feedback thì không |
| X11 | Present extension (`PresentCompleteNotify` mang `ust`/`msc`), GLX_OML_sync_control | Suy từ `msc` | `PresentCompleteNotify` | Có một phần: acquire của Vulkan FIFO. winit X11 `pre_present_notify` là `// TODO timer` |

Hai ràng buộc chung:

- `fifo-v1` cho phép compositor bỏ qua barrier khi surface bị che hoặc ngoài màn hình ("Clients must use an additional
  mechanism such as frame callbacks"). `wl_surface.frame` cũng không gửi khi surface không hiện. Vì vậy vòng lặp
  render không được chỉ dựa vào acquire bị chặn: khi không có frame callback thì dừng vẽ animation.
- Mọi nguồn đều trả thời gian theo đồng hồ riêng (mach, QPC, `CLOCK_MONOTONIC`). wgpu có
  `Adapter::get_presentation_timestamp` để đổi về `Instant` (`references/wgpu/wgpu/src/api/adapter.rs:201-213`,
  `wgpu-types/src/surface.rs:936-975`).

### 2.3 winit và wgpu cho gì

**winit**

- **0.30.13 (đang dùng) và master (f0abec9, 0.31 beta.4 ngày 2026-10-24):** không có sự kiện vsync. `request_redraw`
  chỉ được căn theo nhịp hệ thống ở Windows (`WM_PAINT`), Wayland (khi dùng `pre_present_notify`) và Web
  (`requestAnimationFrame`) (`references/winit/winit-core/src/window.rs:737-763`).
- **macOS:** `request_redraw` chỉ đưa id cửa sổ vào hàng chờ, phát ở cuối vòng event loop
  (`winit-0.30.13/src/platform_impl/macos/app_state.rs:277-300`, `:384`), không theo display link.
  `pre_present_notify` không làm gì (`window_delegate.rs:921`).
- **Tài liệu `ControlFlow::WaitUntil`** khuyên ứng dụng muốn chạy đúng tần số màn hình dùng `Poll` cộng vsync của API
  đồ hoạ (`winit-core/src/event_loop/mod.rs:560-564`). Code hiện tại (`WaitUntil(now + 16 ms)`) đi ngược lời khuyên này
  và không đúng ở màn 120 Hz.
- **Issue #2412** "Implement VSync source (frame pacing)" vẫn mở, gắn milestone 0.31.0, đề xuất `WindowEvent::Frame`
  + `Window::request_frame()`. PR #4776 (`CADisplayLink` qua `-[NSView displayLinkWithTarget:selector:]`, có
  `display_link_target_timestamp()`) bị đóng không merge ngày 2026-10-20.
- **Tần số màn hình:** `MonitorHandle::refresh_rate_millihertz` cho chu kỳ danh nghĩa (macOS đọc từ `CVDisplayLink`,
  `winit-appkit/src/monitor.rs:343-352`). Không cho pha.
- **Dấu thời gian sự kiện:** `WindowEvent` không mang thời điểm. Platform thread phải tự đóng dấu `Instant::now()`
  lúc nhận; sai số bằng độ trễ của event loop. Đây là một lý do nữa để platform thread không làm gì nặng.

**wgpu**

- **30.0.2 không có API phản hồi trình chiếu hay present-at-time.** Issue #9856 (2026-07, mở) và tracking #2869 (mở
  từ 2022). `VK_GOOGLE_display_timing` chỉ có trong wgpu-hal (`set_next_present_time`,
  `references/wgpu/wgpu-hal/src/vulkan/mod.rs:264-289`), dùng qua `as_hal` là `unsafe`.
- **`desired_maximum_frame_latency`:** Vulkan số ảnh = giá trị + 1; Metal `maximumDrawableCount` = giá trị + 1; DX12
  `SetMaximumFrameLatency` + waitable (`wgpu-types/src/surface.rs:856-866`; `wgpu-hal-30.0.2/src/metal/surface.rs:331`).
  Với 1: acquire bị chặn tới khi ảnh trước được lật lên. Đó là nhịp mình dùng.
- **`Queue::present_with_damage`** mới ở Unreleased (`references/wgpu/CHANGELOG.md:179`).
- **Vulkan:** `VK_EXT_present_timing` phát hành ở Vulkan 1.4.335 (2025-11-28); Mesa 26.1 hiện thực trên Wayland và
  nhiều driver. Khi wgpu đưa ra API công khai, mình lấy được thời điểm hiện thật và đặt thời điểm hiện mong muốn.

### 2.4 Thiết kế đồng hồ frame của render thread

**Hôm nay (không `unsafe`, không đợi upstream): lấy acquire làm nhịp, kèm bộ ước lượng pha.**

1. Surface: `AutoVsync` (FIFO), `desired_maximum_frame_latency: 1`.
2. Khi có việc, render thread gọi `get_current_texture()`. Nếu lệnh này bị chặn (> ~0,5 ms), thời điểm trả về `t_acq`
   rất gần một vblank `V_k`:
   - DX12 chờ waitable object;
   - Vulkan FIFO chờ ảnh được nhả lúc lật;
   - Metal chờ drawable rảnh.
   Frame vẽ lúc này hiện ở `V_{k+1}`, nên `present_at = V_k + chu_kỳ`.
3. **Bộ ước lượng pha:** chu kỳ danh nghĩa lấy từ `refresh_rate_millihertz`; pha lọc từ các `t_acq` bị chặn (hồi quy
   tuyến tính trên ~16 mẫu gần nhất, bỏ mẫu lệch quá ¼ chu kỳ). Khi acquire không bị chặn (frame đầu sau lúc rảnh),
   dùng lưới pha đã ước lượng để tính `present_at`.
4. **Thứ tự trong một frame:**
   - acquire;
   - tick compositor ở `present_at`;
   - phát `BeginMainFrame`;
   - chờ commit tới deadline;
   - vẽ, `pre_present_notify`, present.
   Giữ drawable trong lúc chờ UI là chấp nhận được, vì deadline nằm trước vblank kế.
5. **Bắt đầu sớm khi rảnh:** khi input đến lúc mọi thứ đang ngủ, render cấp token ngay với `present_at` từ lưới pha,
   không acquire trước. UI dựng xong thì render mới acquire và vẽ.
6. **Wayland:**
   - gọi `pre_present_notify` mỗi lần present;
   - platform thread chuyển `RedrawRequested` (frame callback) sang render thread như tín hiệu "surface đang hiện";
   - không có callback trong 2 chu kỳ thì render dừng animation, và tiếp tục khi callback trở lại.
7. **Nhiều màn hình, đổi tần số:** `ScaleFactorChanged`/đổi monitor thì đặt lại bộ ước lượng. Màn VRR (ProMotion,
   FreeSync) thì chu kỳ không cố định; dùng chu kỳ ngắn nhất và để acquire điều tiết.

**Khi upstream có, thay bằng nguồn chính xác** (không đổi gì ngoài module đồng hồ):

- **winit #2412** (`WindowEvent::Frame` với thời điểm hiển thị mục tiêu): đóng góp bản macOS dùng `NSView.displayLink`
  (lấy `targetTimestamp`), bản Wayland dùng frame callback + `wp_presentation`, bản Windows dùng composition clock.
  Sự kiện đến ở platform thread và được chuyển sang render thread (một bước channel, vài µs).
- **wgpu #2869/#9856** (present id + thời điểm đã hiện): dùng để hiệu chỉnh pha và đếm frame rớt thật cho devtools.
- Hai đóng góp này là việc của dự án, không phải điều kiện để bắt đầu.

**Bác bỏ:**

- **`CAMetalDisplayLink` như GPUI** (`references/zed/crates/gpui_apple/src/display_link.rs`): nó tự cấp drawable,
  trong khi wgpu tự lấy drawable bằng `nextDrawable` (`wgpu-hal-30.0.2/src/metal/surface.rs:376`). Hai cơ chế không
  ghép được nếu không có API mới trong wgpu. PR winit #4776 bị đóng cũng vì lý do này.
- **Một crate nội bộ có `unsafe` để gọi display link:** trái `forbid(unsafe_code)` ("code của mình").
- **Timer 16 ms:** sai ở 120 Hz, lệch pha với vsync.

### 2.5 Lấy mẫu lại input và dự đoán scroll

**Input con trỏ (UI thread):**

- Các `PointerMoved` trong một frame được gộp. Ở `BeginMainFrame`, vị trí kéo (drag) được lấy mẫu lại tại
  `present_at − 5 ms`:
  - nội suy giữa hai mẫu kẹp thời điểm đó;
  - nếu mẫu cuối cũ hơn thời điểm đó, ngoại suy tuyến tính tối đa `min(8 ms, ½ khoảng cách hai mẫu cuối)`;
  - mẫu cách nhau dưới 2 ms thì không dự đoán.
- Đây đúng là hằng số của Android (`frameworks/native/libs/input/InputConsumer.cpp:148-161`, `:407-410`, `:634`) và
  `linear_resampling` của Chromium (`ui/base/prediction/linear_resampling.cc:18-46`).
- Áp cho: kéo slider, kéo thả, kéo chọn text, resize cột bảng. Không áp cho click và nhấn phím: chúng đi đúng thứ tự
  và đúng toạ độ gốc.
- Hover dùng toạ độ đã lấy mẫu lại để không nhấp nháy khi di nhanh qua biên.

**Scroll (render thread):**

- Delta từ touchpad đến theo nhịp của thiết bị, không theo vsync. Cộng thẳng vào frame thì bước nhảy không đều.
- Render giữ hàng các `ScrollInput` có dấu thời gian. Ở mỗi frame, nó tính offset tích luỹ tại `present_at` bằng dự
  đoán tuyến tính (mặc định của `ScrollPredictor` là `linear_resampling`,
  `third_party/blink/renderer/platform/widget/input/scroll_predictor.cc:31-32`).
- Dừng dự đoán khi sự kiện cuối đã quá 35 ms (`kScrollPredictorMaxResampleTime`,
  `third_party/blink/common/features.cc:1838-1843`), để không có "phantom scroll". Giới hạn chung của Chromium:
  `kMaxResampleTime = 20 ms`, `kMaxPredictionTime = 25 ms` (`ui/base/prediction/input_predictor.h:76-86`).
- Phần đã dự đoán mà không xảy ra được trả lại ở frame sau, không cộng dồn sai lệch. Bất biến 1.8.4 vẫn giữ trên
  tổng delta thật.
- Kalman/LSQ (có trong Chromium) để dành cho bút và kéo bằng touch. Cần bench trên log scroll thật trước khi đổi mặc
  định. Bench ở đây là để kiểm, không phải điều kiện để làm.

**Test:**

- Phát lại log sự kiện thật (touchpad macOS, chuột có nấc, libinput) với đồng hồ giả 60/120/144 Hz.
- Đo độ lệch chuẩn của bước dời mỗi frame (độ giật) và sai số so với vị trí thật tại `present_at`.
- Ngưỡng hồi quy trong CI.

### 2.6 Nguồn chính đã kiểm

| Chủ đề | Nguồn |
| --- | --- |
| Thứ tự frame cc, commit chặn main thread, scroll delta theo `BeginFrameArgs`, high latency mode | `docs/how_cc_works.md:65`, `:77`, `:82`, `:317-329` (chromium.googlesource.com/chromium/src/+/main) |
| Commit trong code | `cc/trees/proxy_main.cc:346-352`, `:555-569` |
| Scroll offset đồng bộ hai chiều | `cc/base/synced_property.h:11-21` (`PullDeltaForMainThread`, `PushMainToPending`, `PushPendingToActive`); `cc/trees/property_tree.h:62` |
| Chế độ deadline | `cc/scheduler/scheduler_state_machine.cc:1017-1024`, `:1336-1364` |
| Lý do scroll phải qua main, hit test trên compositor | `cc/input/main_thread_scrolling_reason.h:24-68`; `cc/input/input_handler.h:113`, `:236-240` |
| Dự đoán input | `ui/base/ui_base_features.cc:375-383`; `ui/base/prediction/input_predictor.h:76-86`; `linear_resampling.cc:18-46`; `third_party/blink/renderer/platform/widget/input/scroll_predictor.cc:31-43`, `:243-262`; `third_party/blink/common/features.cc:1838-1843` |
| Android lấy mẫu lại | `frameworks/native/libs/input/InputConsumer.cpp:148-161`, `:407-410`, `:634`; `libs/input/Resampler.cpp:58-64` |
| Android RenderThread | `frameworks/base/libs/hwui/renderthread/DrawFrameTask.cpp:64`, `:82-86`, `:105-196`, `:219-221` |
| Choreographer | https://developer.android.com/reference/android/view/Choreographer.FrameTimeline (`getExpectedPresentationTimeNanos`, `getDeadlineNanos`, API 33) |
| Apple | https://developer.apple.com/documentation/quartzcore/cadisplaylink/targettimestamp ; https://developer.apple.com/documentation/appkit/nsview/displaylink(target:selector:) ; https://developer.apple.com/documentation/quartzcore/cametaldisplaylink ; https://developer.apple.com/documentation/quartzcore/cametallayer/presentswithtransaction ; https://developer.apple.com/documentation/metal/mtldrawable/presentedtime |
| Windows | https://learn.microsoft.com/en-us/windows/uwp/gaming/reduce-latency-with-dxgi-1-3-swap-chains ; https://learn.microsoft.com/en-us/windows/win32/api/dxgi/ns-dxgi-dxgi_frame_statistics ; https://learn.microsoft.com/en-us/windows/win32/api/dcomp/nf-dcomp-dcompositionwaitforcompositorclock |
| Wayland | `wayland.xml:1628-1658` (`wl_surface.frame`); `stable/presentation-time/presentation-time.xml:223-248`; `staging/fifo/fifo-v1.xml`; `staging/commit-timing/commit-timing-v1.xml`; bảng hỗ trợ compositor trên https://wayland.app/protocols ; Mesa 24.3.0 và 26.1.0 release notes (https://docs.mesa3d.org/relnotes/) |
| X11 | `presentproto.txt:235-242`, `:495-530` (xorgproto); GLX_OML_sync_control (registry.khronos.org) |
| Vulkan | https://docs.vulkan.org/refpages/latest/refpages/source/VK_EXT_present_timing.html ; Vulkan-Docs `ChangeLog.adoc:1663-1705` (1.4.335) |
| wgpu | github.com/gfx-rs/wgpu issues #2869, #9856 |
| winit | github.com/rust-windowing/winit issue #2412, PR #4776, #2535, #2896; releases (v0.31.0-beta.4, 2026-10-24) |

Chưa kiểm được từ nguồn chính:

- Phía UI của Android ghi DisplayList thế nào (chỉ đọc phía RenderThread).
- `ViewPropertyAnimator` có đi đường RenderThread hay không.
- Render server của Core Animation là tiến trình riêng: chỉ có trong bản ghi WWDC14, không có trong tài liệu viết.

---

## 3. Layout song song

### 3.1 Taffy cho phép gì

Nguồn: `references/taffy/src/tree/traits.rs` (cùng trait với 0.15.1).

- **Thuật toán chỉ thấy cây qua trait, và mọi lần đi xuống con đều qua `&mut self`:**
  - `LayoutPartialTree::compute_child_layout(&mut self, node_id, inputs) -> LayoutOutput`;
  - `set_unrounded_layout(&mut self, ..)`;
  - `CacheTree::cache_store(&mut self, ..)`, nhưng `cache_get(&self, ..)`.
  - Vì vậy trong một lần gọi thuật toán (flex, grid, block) không có song song: con được layout lần lượt.
- **"Partial tree" theo từng container:**
  - Trait chỉ hỏi con của node đang xét (`child_ids`, `child_count`, `get_child_id`).
  - Servo dựng một view mới cho mỗi container, id con là chỉ số cục bộ `0..n`
    (`references/servo/components/layout/taffy/layout.rs:72-147`).
  - Tức là view chỉ cần thấy một cây con, không cần cả cây: điều kiện để chia cây cho nhiều thread.
- **Đường tắt cho kích thước đã biết:** flex trả ngay khi `RunMode::ComputeSize` và cả hai chiều đã biết từ input hoặc
  style (`references/taffy/src/compute/flexbox.rs:307-319`). Một ranh giới có kích thước định sẵn nên không bị đi vào
  khi cha đo.
- **Đầu vào của các lần layout con trong pass cuối đã biết trước khi gọi:**
  - flex `calculate_layout_line` (`flexbox.rs:2738-2799`) gọi `calculate_flex_item` → `compute_child_layout` cho từng
    item với `target_size` đã chốt;
  - offset chính cộng dồn từ kích thước đích và margin, không từ output;
  - tương tự grid (`grid/mod.rs:785`) và `determine_hypothetical_cross_size` (`flexbox.rs:2003-2101`).
  - Block thì không: margin collapse và float nối các anh em theo thứ tự (`block.rs:919`, `:1351`).
- **`compute_cached_layout`** (`compute/mod.rs:333-366`) hỏi `cache_get` rồi `cache_store` trên chính node. Cache nằm
  trên node, nên ai sở hữu node thì sở hữu cache.
- **Absolute bị "hoist"** lên containing block qua `LayoutContainingBlock::add_hoisted_children` (`traits.rs`, đoạn
  `LayoutContainingBlock`). Nếu containing block nằm ngoài phần cây mà một job sở hữu, job đó phải ghi ra ngoài. Đây là
  lý do một đảo phải là containing block cho absolute bên trong nó.

### 3.2 Servo và Ladybird

| | Servo | Ladybird |
| --- | --- | --- |
| Song song ở đâu | Item của flex sau khi giải kích thước chính (`flexbox/layout.rs:1247-1259`), dòng flex (`:1188-1198`), block con (`flow/mod.rs:886-897`), ô bảng (`table/layout.rs:1145-1152`), absolute (`positioned.rs:489-494`), dựng cây hộp (`flow/construct.rs:316-319`) | "Lay out ahead": đoán input của con, layout trước trên pool, rồi lượt tuần tự lấy từ cache (`layout/block_formatting_context.rs:5866-5900`); dùng cho block, flex (`flex_formatting_context.rs:2355`, `:2410`), grid (`grid_formatting_context.rs:4070`, `:4113`), kích thước nội tại (`intrinsic_sizing.rs:323`) |
| Ngưỡng | `should_parallelize_layout`: đủ số job có kích thước cây con tối thiểu (`context.rs:69-79`); kích thước cây con lưu sẵn trên box (`layout_box_base.rs:61-63`) | Ít nhất 2 job; ≥128 hộp khi đẩy sang pool, ≥64 khi đã ở trong pool; đếm tối đa 16 hộp mỗi job (`layout/parallel_layout.rs:50-101`) |
| Ghi kết quả thế nào | Mỗi box có cache sau `AtomicRefCell` và cờ `AtomicBool` (`layout_box_base.rs:44-57`); job trả fragment bất biến | Cột của pass có `UnsafeCell` + `unsafe impl Sync`, an toàn nhờ quy ước "chỉ ghi dòng trong cây con của mình" (`layout/pass_column.rs:7-65`); debug kiểm bằng nhãn pre-order (`parallel_layout.rs:320-354`, `SubtreeLease`) |
| Pool | rayon toàn cục của layout | rayon riêng, ¾ số core, tối đa 8 (`style_layout_pool.rs:14-29`) |
| Kiểm tính tất định | — | Chế độ chạy job theo thứ tự ngược trên thread gọi (`parallel_layout.rs:12-41`, `LIBWEB_VERIFY_LAYOUT_FORKS=reversed`) |

Bài học:

- Cả hai song song ở mức "các con độc lập của một container", sau khi đầu vào của con đã biết.
- Servo trả giá bằng `AtomicRefCell` trên mỗi box (kiểm mượn lúc chạy). Ladybird trả bằng `unsafe` cộng quy ước. Mình
  không muốn cả hai, nên phải để quyền sở hữu tự chia cây.

### 3.3 Các cách chia `&mut` an toàn

| Cách | Mô tả | Ưu | Nhược | Kết luận |
| --- | --- | --- | --- | --- |
| A. Khoá theo node (`AtomicRefCell`/`Mutex` mỗi node) | Như Servo | Cây dạng gì cũng được | Atomic ở mỗi lần đọc/ghi, lỗi mượn chỉ thấy lúc chạy | Bỏ |
| B. Cây sở hữu lồng nhau (`Vec<Box<Node>>` con) | `children.par_iter_mut()` tự rời nhau | Không atomic | Tra node theo id cần đường đi; binding reactive ghi vào node theo id trở nên đắt | Bỏ cho cả cây |
| C. Một arena pre-order, `split_at_mut` | Cây con là khoảng liên tục | Chia O(1), không atomic | Chèn/xoá giữa cây làm vỡ thứ tự; phải nén lại cả arena | Chỉ dùng bên trong một đảo nhỏ |
| D. Arena theo đảo (đề xuất) | Mỗi ranh giới layout có `Vec<Node>` riêng; `Vec<Island>`; một đợt dùng `par_iter_mut` | Không atomic, không `unsafe`, `&mut` rời nhau do kiểu bảo đảm; sửa cấu trúc chỉ chạm một đảo | Khi trạng thái ranh giới đổi phải chuyển node giữa các đảo | **Chọn** |
| E. Đọc chung, ghi cục bộ, gộp sau | Job đọc `&Tree`, trả về cache và layout mới, thread gọi ghi lại | Đơn giản | Taffy cần `&mut` để ghi cache trong lúc chạy; phải bọc lại toàn bộ | Dùng cho phần kết quả nhỏ (overflow, hoisted) |

### 3.4 Thiết kế đích: layout theo đảo

**Đảo là gì.** Node R là gốc một đảo khi cả ba điều sau đúng:

1. **Kích thước không phụ thuộc nội dung** (quy tắc Flutter `object.dart:2870`: `!parentUsesSize || sizedByParent ||
   constraints.isTight`). Trong CSS là: width và height xác định từ style, hoặc cha luôn đưa ràng buộc chặt (ô grid
   track cố định, item flex `stretch` trong dòng có kích thước biết trước, dòng bảng chiều cao cố định).
2. **Containment layout:** là formatting context độc lập, là containing block cho absolute bên trong (position khác
   `static` hoặc có transform). Cha không đọc baseline của nó (không `align-items: baseline` trên nó).
3. **Hoặc** là gốc layer tách riêng (`Deferred`: popover, dialog, menu; `layout.rs:5-8`), gốc nội dung cuộn, một dòng
   của danh sách ảo.

Overflow (`content_size`) của đảo con không đổi kích thước của ai. Nó chỉ dùng cho tầm cuộn của scroll container tổ
tiên, nên được gộp sau khi đợt xong (cách E).

**Cấu trúc:**

```rust
pub struct Islands {
    islands: Vec<Island>,                 // chỉ số ổn định + free list + generation
    depth_order: Vec<IslandId>,           // gom theo độ sâu, cập nhật khi cấu trúc đổi
}

pub struct Island {
    nodes: Vec<Node>,                     // style, cache Taffy, layout chưa làm tròn và đã làm tròn, cache shape text
    root: LocalId,
    parent: Option<(IslandId, LocalId)>,  // stub trong đảo cha
    input: Option<LayoutInput>,           // ràng buộc cha đưa lần gần nhất
    origin: Point,                        // toạ độ tuyệt đối của gốc, cho làm tròn
    dirty: bool,
}

pub enum NodeKind { Box(..), Text(..), IslandStub { child: IslandId, last_input: LayoutInput, size: Size } }
// NodeId của Taffy = (IslandId, LocalId) gói vào u64; view của một đảo chỉ nhận LocalId.
```

**Một lượt layout:**

1. **Tuần tự trên UI thread** (đã có `&mut Islands`):
   - áp các setter đã bị signal làm bẩn vào node (style, text);
   - so style trước khi đánh dấu bẩn;
   - sửa cấu trúc (reconciler);
   - chuyển node giữa các đảo nếu điều kiện ranh giới đổi.
   - Đánh dấu bẩn dừng ở gốc đảo, không đi tiếp lên cha.
2. **Theo đợt:** đợt k gồm các đảo bẩn ở độ sâu k mà đảo cha đã xong.
   - `islands.par_iter_mut().filter(|i| i.dirty && i.depth == k)`, mỗi job một `&mut Island`.
   - Job chạy Taffy trên view của đảo, với `input` đã lưu.
   - Gặp `IslandStub`: tính kích thước từ input và style (không cần nội dung theo điều kiện 1), ghi `last_input`. Nếu
     input đổi thì trả `ChildInputChanged(child)`.
3. **Thread gọi gom kết quả:**
   - đảo con có input đổi thì đánh dấu bẩn cho đợt k+1;
   - gộp overflow vào scroll container;
   - ghi `origin` cho đảo con để làm tròn.
4. **Lặp** tới khi không còn đảo bẩn. Số đợt bằng độ sâu lồng của đảo, thường 2–5.
5. **Làm tròn** (`round_layout` cộng dồn toạ độ tuyệt đối) chạy trong mỗi job, bắt đầu từ `origin` của đảo, nên
   không cần thêm một lượt.

**Ranh giới động.** Flutter quyết định ranh giới ở mỗi lần layout. Ở đây việc chuyển node giữa đảo chỉ làm được ở bước
1 (tuần tự). Vì vậy:

- điều kiện tĩnh (style) được xét ở bước 1;
- điều kiện động (cha đưa ràng buộc chặt) được ghi lại trong lúc layout và áp ở frame sau, có trễ (hysteresis), ví dụ
  chặt 2 frame liên tiếp mới tách thành đảo, lỏng 1 lần thì nhập lại.
- Node chưa được tách vẫn hưởng cache Taffy như thường. Kết quả layout không phụ thuộc cách chia, chỉ thời gian khác.

**Mức thứ hai: song song bên trong một đảo.** Dùng cho đảo lớn mà nội dung quyết định kích thước, chủ yếu lúc layout
lạnh và đổi kích thước cửa sổ.

- **Taffy:** đề xuất upstream một phương thức mặc định:

  ```rust
  fn compute_child_layouts(&mut self, jobs: &mut [(NodeId, LayoutInput, LayoutOutput)]) {
      for (node, input, out) in jobs { *out = self.compute_child_layout(*node, *input); }
  }
  ```

  Flex gọi nó ở `calculate_layout_line` và `determine_hypothetical_cross_size`, grid ở pass căn chỉnh. Mặc định vẫn
  tuần tự, nên không đổi hành vi cho ai.
- **Phía mình:**
  - node trong đảo xếp theo pre-order, nên cây con của các con của một container là các khoảng liền nhau;
  - `split_at_mut` lặp lại cho mỗi job một `&mut [Node]` của đúng cây con nó;
  - view của job là `(slice, offset)`.
- **Hoist absolute:** absolute có containing block nằm ngoài slice thì job không ghi ra ngoài mà trả về trong kết quả
  (cách E). Cần kiểm lại trong mã hoist của Taffy (`collect_oof_candidates`, `flexbox.rs:2890`) trước khi làm.
- **Giữ pre-order:** mỗi lần sửa cấu trúc trong đảo thì nén lại đảo đó, O(kích thước đảo). Đảo nhỏ nhờ ranh giới, nên
  chấp nhận được.
- **Ngưỡng theo Ladybird:** ít nhất 2 job có ≥16 node, tổng ≥128 node. Cây con lưu sẵn số node như Servo.

**Pool:**

- `rayon::ThreadPool` riêng cho layout, ¾ số core logic, tối đa 8 (lý do của Ladybird: thêm thread không nhanh hơn mà
  tốn bộ nhớ, `style_layout_pool.rs:14-29`).
- Không dùng pool toàn cục, để raster pool của render thread không giành thread.
- UI thread gọi `pool.install` và chờ. Không đáng tự làm việc trong lúc chờ, vì đợt nhỏ thì đã chạy tuần tự.

### 3.5 Text trong layout song song

- **Đo text là việc tốn nhất của lá.** Ngoài pool, đo text cần context có trạng thái thay đổi được.
- **Cache shape và ngắt dòng nằm trên chính node text** (mục 5.5 điểm 6 của tài liệu chính), tức là thuộc đảo, nên
  không có cache chung để tranh nhau.
- **Mỗi thread của pool có `parley::LayoutContext` riêng** (`thread_local!`), cùng một bản clone của `fontique::Collection`
  ở chế độ `shared: true` và `SourceCache` riêng (`references/parley/fontique/src/collection/mod.rs:36-60`, `:88-91`;
  `parley/src/font.rs:12-15`).
  - Ở chế độ shared, font đăng ký thêm ở một thread hiện ra ở các bản clone khác.
  - Nhược điểm: lần đầu mỗi thread phải nạp lại font vào `SourceCache` của nó. Font của UI ít, nên chấp nhận.
- **Raster glyph không thuộc layout:** chuyển sang render thread (mục 1.3).

### 3.6 Bất biến và kiểm thử

Bất biến:

1. **Layout là hàm thuần trên dữ liệu node.** Job layout không đọc signal, không gọi closure của component.
   - Bảo đảm bằng kiểu: job phải `Send`; handle reactive và closure của component là `!Send` (`reactive.rs:7` đã ghi
     "No Send/Sync"; giữ như vậy cho cả handle `Copy` mới bằng `PhantomData<*const ()>`).
   - Setter nhận closure được chạy ở bước 1 (tuần tự), ghi giá trị vào node.
2. **Kết quả không phụ thuộc số thread, thứ tự job hay cách chia đảo** (so từng bit f32). Mỗi node chạy đúng chuỗi phép
   tính như khi tuần tự.
3. **Ranh giới đúng:** kích thước gốc đảo tính từ stub bằng kích thước khi layout cả đảo con. Debug build kiểm mỗi lần.
4. **Đánh dấu bẩn dừng ở gốc đảo;** đảo không bẩn và input không đổi thì không chạy.

Kiểm thử:

| Test | Cách làm |
| --- | --- |
| Tất định | Mỗi scenario layout ba lần: 1 thread, N thread, thứ tự ngược trên thread gọi (như `ForkMode::ReversedOnCallingThread` của Ladybird); so từng bit |
| Ranh giới | Tắt tách đảo (mọi thứ một đảo) và so với có tách; so từng bit |
| Tăng dần bằng dựng lạnh | Có sẵn trong kế hoạch (mục 8.3); chạy ở cả chế độ song song |
| Cây ngẫu nhiên có seed | Sinh cây với ranh giới ngẫu nhiên, sửa ngẫu nhiên (thêm, xoá, đổi style làm đổi trạng thái ranh giới), so với oracle `TaffyTree` dựng lạnh |
| Fixture Chrome | 1.689 fixture của Taffy chạy qua cây đảo |
| Hiệu năng | Bench layout lạnh bảng 65k node và trang shadcn đầy đủ ở 1/2/4/8 thread; ghi tỉ lệ tăng tốc và chi phí khởi động pool |
| Không `unsafe` | Đã có `forbid(unsafe_code)`; `cargo geiger` hoặc tương đương trong CI chỉ để liệt kê `unsafe` trong phụ thuộc mới (rayon, arc-swap) |

### 3.7 Xung đột và rủi ro

Xung đột:

- **Mục 8.2 của tài liệu chính** ghi "song song hoá layout không phải mục tiêu hiện tại". Theo AGENTS.md ("best design
  now"), thiết kế đích là cây đảo ngay từ đầu. Cây đảo cũng chính là cách hiện thực ranh giới layout của mục 5.5
  điểm 3, nên không phải làm hai lần.
- **Mục 5.5 điểm 1** ("cây node giữ qua frame, một cây") đổi thành "cây đảo", NodeId gói `(IslandId, LocalId)`.

Rủi ro:

- **Hook batch của Taffy** là thay đổi upstream, có thể không được nhận hoặc đổi tên. Mức một (giữa các đảo) không
  phụ thuộc nó.
- **Ranh giới sai thì kết quả sai, không chỉ chậm:** nếu kích thước gốc đảo thật ra phụ thuộc nội dung (ví dụ
  `min-height: auto` của flex item, `aspect-ratio`, `fit-content`). Bất biến 3.6.3 bắt lỗi này trong debug.
- **Rayon và tràn stack:** Taffy đệ quy theo độ sâu cây. Thread pool cần stack đủ lớn (Ladybird kiểm
  `stack_has_room_for_forked_jobs`, `parallel_layout.rs:146-149`). Đặt `stack_size` cho pool bằng stack của UI thread.
- **Lợi ích thật nằm ở layout lạnh và resize.** Layout tăng dần thường đã dưới 1 ms (mục 5.2), khi đó ngưỡng giữ mọi
  thứ tuần tự. Chi phí đánh thức pool vài trăm µs (Ladybird đo, `parallel_layout.rs:166-170`) phải nằm ngoài đường
  nóng.

---

## 4. Tổng hợp xung đột với kế hoạch hiện tại

| Kế hoạch hiện tại | Đề xuất | Chỗ đổi |
| --- | --- | --- |
| UI thread là main thread (mục 8.2) | Platform thread riêng trên main; UI thread riêng | `window.rs`, `app.rs::run`, accesskit, IME |
| Một thread, render thread "về sau" (mục 6.7 điểm 14) | Render thread ngay, commit đồng bộ theo deadline | `gpu/mod.rs`, `scene.rs`, `app.rs` |
| `Renderer::render(&Scene, &mut TextSystem)` | Render tự raster glyph từ `Arc` dữ liệu font | `scene.rs`, `gpu/mod.rs`, `text.rs` |
| Scroll đi qua layout, bounds cộng offset | Scroll là property; render scroll; UI nhận delta | `interact.rs`, `layout.rs`, `scroll.rs` |
| Animation đọc `clock::now()` và chạy cả pipeline mỗi frame | Animation Property chạy trên compositor | `motion.rs`, `clock.rs` |
| `FRAME_INTERVAL` 16 ms, `WaitUntil` | Nhịp từ render thread, `present_at` | `window.rs`, `clock.rs` |
| `desired_maximum_frame_latency: 2` | 1 (mục 6.7 điểm 13 đã nêu) | `gpu/mod.rs:233` |
| Layout song song "không phải mục tiêu" | Cây đảo + đợt song song | `layout.rs` |

## 5. ADR cần viết

| ADR mới | Thay thế | Nội dung |
| --- | --- | --- |
| Ba thread: platform, UI, render | Phần threading của mục 8.2 và ADR-0011 (renderer chạy trong `draw` của main) | Sở hữu, thông điệp, token chờ, resize, mất device |
| Commit theo deadline, scroll và animation trên compositor | — | `Commit`, `Presented`, scroll đồng bộ hai chiều, hit test theo `Presented` |
| Thời gian frame là thời điểm hiển thị dự đoán | `clock::begin_frame` lấy giờ bắt đầu dựng | Nguồn vsync, `present_at`, lấy mẫu lại input |
| Layout theo đảo | Bổ sung ADR "layout trên cây giữ lại" (mục 9.3) | Điều kiện đảo, đợt, bất biến tất định |

## 6. Nguồn

Trong repo:

- `crates/gui/src/window.rs`, `app.rs`, `gpu/mod.rs`, `scene.rs`, `clock.rs`, `interact.rs`, `motion.rs`, `layout.rs`
- `references/taffy/src/tree/traits.rs`, `compute/mod.rs`, `compute/flexbox.rs`, `compute/block.rs`, `compute/grid/`
- `references/servo/components/layout/` (`context.rs`, `layout_box_base.rs`, `flexbox/layout.rs`, `flow/mod.rs`,
  `taffy/layout.rs`, `table/layout.rs`, `positioned.rs`)
- `references/ladybird/Libraries/LibWeb/Rust/src/` (`render_state.rs`, `render_state/clock.rs`,
  `render_state/clock/hover.rs`, `render_state/wait.rs`, `stage_thread.rs`, `paint_stage.rs`, `cow_column.rs`,
  `fork.rs`, `style_layout_pool.rs`, `layout/parallel_layout.rs`, `layout/pass_column.rs`,
  `layout/block_formatting_context.rs`, `painting/published_frame.rs`)
- `references/flutter/packages/flutter/lib/src/rendering/object.dart:2870`
- `references/bevy/crates/bevy_render/src/pipelined_rendering.rs`
- `references/zed/crates/gpui_apple/src/display_link.rs`, `references/zed/crates/gpui_macos/src/window.rs`
- `references/parley/fontique/src/collection/mod.rs`, `references/parley/parley/src/font.rs`
- `references/winit` (master f0abec9): `winit-core/src/window.rs:737-797`, `winit-core/src/event_loop/mod.rs:555-566`,
  `winit-x11/src/window.rs:2273-2276`, `winit-wayland/src/window/common.rs:63-64`
- `references/wgpu` (c8265cc): `CHANGELOG.md:179`, `:274`, `wgpu-types/src/surface.rs:856-866`, `:936-975`,
  `wgpu-hal/src/vulkan/mod.rs:264-289`, `wgpu-hal/src/dx12/mod.rs:1325-1345`, `:1411`
- crate đã tải: `winit-0.30.13` (`src/window.rs:611-636`, `src/platform_impl/macos/app_state.rs:277-300`, `:384`),
  `wgpu-hal-30.0.2` (`src/metal/surface.rs:331-339`, `src/metal/mod.rs:802-825`)

Web: xem 2.6.
