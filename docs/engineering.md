# Các bài toán kỹ thuật của shadcn-rs

Trang này liệt kê các bài toán kỹ thuật mà toolkit `gui` phải giải. Mỗi mục nêu bài toán, chỗ nó khó (các
toolkit khác gãy ở đâu), cách ta giải, trạng thái hiện tại, và nguồn chính thức. Trang này chỉ là mục lục. Nội
dung gốc nằm trong ADR (`docs/adr/`), kế hoạch (`docs/plan-2026-11-21.md`), các ghi chú nghiên cứu
(`docs/research-*.md`) và `docs/decisions.tsv`. Khi trang này lệch với các nguồn đó, nguồn đúng, và cần sửa trang
này.

Trạng thái: **xây xong** (đã có code và test), **đang xây**, **đề xuất** (ADR proposed), **mở** (chưa ai giải,
kể cả ta).

Cập nhật lần cuối: 2026-12-07.

---

## 1. Lõi reactive và component

### 1.1 Signal tăng dần mà không cần `unsafe`
- **Bài toán.** Cần một đồ thị signal/computed/effect có tính chính xác và tốc độ ngang alien-signals (Vue 3.6),
  nhưng workspace cấm `unsafe` và cấm phụ thuộc vào trạng thái toàn cục không an toàn.
- **Chỗ khó.** Crate `alien-signals-rs` khai báo `Sync` cho một arena static toàn cục, không bao giờ thu hồi bộ
  nhớ, handle không có generation, và có 63 chỗ `unsafe`.
- **Cách giải.** Viết lại thuật toán alien-signals trên một arena `thread_local`, id có generation, free list.
  Propagate và dirty-check chạy vòng lặp (không đệ quy) bằng cờ bit. Link được dùng lại theo thứ tự đọc. Computed
  lười và tự hủy đăng ký khi không còn ai theo dõi.
- **Trạng thái.** Xây xong (M1). Có test seed so với oracle tính lại toàn bộ. Crate gốc bị cấm trong `deny.toml`.
- **Nguồn.** [ADR-0012](adr/0012-the-reactive-core-is-alien-signals-on-an-arena.md).

### 1.2 Component chạy đúng một lần
- **Bài toán.** Hover, đổi theme, style hay chế độ sáng/tối không được chạy lại hàm render nào. Chỉ những binding
  đọc giá trị đã đổi mới chạy.
- **Chỗ khó.** Mô hình render rồi so cây (React, và ADR-0013 trước đây) làm việc theo kích thước cây con chứ không
  theo kích thước thay đổi. Mô hình kiểu Solid/Vapor thì dễ để lại giá trị cũ khi body đọc một lần lúc setup.
- **Cách giải.** Body chạy một lần mỗi lần mount và dựng node giữ lại qua frame. Giá trị đổi qua binding. Cấu trúc
  chỉ đổi qua `show` và `each`. `each` có key, dùng LIS, báo key trùng. Đọc signal sinh ra phụ thuộc vào đúng một
  phase của đúng một node.
- **Trạng thái.** Đang xây (M11; K8 sẽ xóa đường cũ). Lỗi giá trị cũ bị chụp lại lúc setup đã thành failure class
  18 và 27.
- **Nguồn.** [ADR-0026](adr/0026-a-component-runs-once.md),
  [ADR-0037](adr/0037-the-slice-select-sleeps-on-one-node-and-run-once-shares-the-mount-until-k8.md).

### 1.3 Mọi lời gọi vào code app đi qua một cổng
- **Bài toán.** Một node bị đóng băng, đã hủy hoặc đã hỏng thì không được chạy thêm bất kỳ code app nào, dù code đó
  nằm trong effect, callback, hook, timer, mail hay task.
- **Chỗ khó.** Nếu mỗi hàng đợi tự kiểm tra trạng thái thì hàng đợi nào quên kiểm tra sẽ chạy code của node đã chết
  (failure class 15; ở K4d, timer của một dòng đang rời đi vẫn chạy).
- **Cách giải.** Mọi lời gọi từ engine vào code app đi qua `engine::turn::reach(site, owner, f)`. Một predicate duy
  nhất trả lời Gone, Frozen hoặc Pending ngay lúc code sắp chạy.
- **Trạng thái.** Đang xây.
- **Nguồn.** [ADR-0036](adr/0036-user-code-is-entered-through-one-gate-that-asks-its-owner.md),
  [ADR-0038](adr/0038-code-that-outlives-its-window-close-runs-in-no-window.md).

### 1.4 Code app sai không làm hỏng engine
- **Bài toán.** Code app có thể panic, gọi ngược vào engine (re-entry), bị hủy khi đang chạy, hoặc trả lời muộn.
  Engine vẫn phải đúng trong các trường hợp đó. Code cố tình phá engine thì nhận một fault ghi rõ nguyên nhân.
- **Cách giải.** Coi đây là mô hình đe dọa chính thức. Mỗi loại lỗi có test trong `docs/failure-classes.md`
  (lớp 1–3, 19, 22). Giá trị engine sống trong `Owned<T: Ending>`, ghi lại world đã tạo ra nó và kết thúc nó trong
  chính world đó.
- **Trạng thái.** Xây xong ở lõi. Mỗi task engine mới phải viết test cho các lớp lỗi nó chạm tới.
- **Nguồn.** `AGENTS.md` (Threat model),
  [ADR-0035](adr/0035-an-engine-value-ends-in-the-world-that-made-it.md).

### 1.5 Chỉ thứ đang được quan sát mới tốn công
- **Bài toán.** Engine giữ mọi thứ đã mount để không mất trạng thái (option của select đang đóng, panel được giữ,
  hàng quanh vùng nhìn). Mỗi lần ghi vào tín hiệu mà một binding đọc đều xin một UI frame, kể cả khi không ai
  thấy node đó, nên chi phí tăng theo những gì app từng mở.
- **Chỗ khó.** Cho ngủ theo scope (Hayai, `EffectScope.pause` của Vue) dừng luôn effect của app. Render thread của
  ta tự cuộn trong vùng prefetch, nên một hàng ngủ ở đó có thể lên màn hình với nội dung cũ. Observer đến muộn một
  frame (Blink) buộc phải mở khóa hai frame.
- **Cách giải.** Định nghĩa observer trước (render thread, hit test, cây accessibility, code app đọc node). Đánh dấu
  trên pha không ai quan sát thì không xin frame; nó chờ ở ranh giới (node `dormant`, node ngoài mọi cull rectangle,
  cửa sổ ẩn) và được phát lại trước paint bởi frame làm nó được quan sát. Chỉ binding bị chặn. Hàng đã dựng của
  list luôn được quan sát. Cold check không đổi.
- **Trạng thái.** Đang xây. Ranh giới node ẩn (`display: none`, D591) và ranh giới `dormant` cho style được bind
  mà chỉ paint đọc (màu, opacity, shadow, ring; D592, D593) đã xây: clippy sạch, các test layout sẵn có qua, chưa
  có test nào đo chính cái cổng. Ranh giới
  ngoài cull rectangle: quyết định không xây (D593), điều kiện xét lại nằm trong ADR. Phép đếm kiểm chứng chưa chạy.
- **Nguồn.** [ADR-0062](adr/0062-work-is-owed-to-what-is-observed.md), D590, D593,
  [research-2026-12-31-observed-work](research-2026-12-31-observed-work.md).

---

## 2. Layout

### 2.1 Layout giữ lại qua frame, tăng dần, song song
- **Bài toán.** Layout lạnh một bảng 65 nghìn node phải xong trong ≤ 15 ms trên 8 core. Một dòng cao thêm 20 px
  trong bảng 5.000 dòng phải xong trong ≤ 0,5 ms.
- **Chỗ khó.** Taffy và layout CSS của trình duyệt gọi đo một con nhiều lần. Song song theo kiểu đoán trước làm hỏng
  tính tất định.
- **Cách giải.** Dùng cây giữ lại, cài trait cấp thấp của Taffy, với `CacheTree` riêng có khóa là đúng những input mà
  node đã đọc. Chỉ chạy song song những câu hỏi mà cha sắp hỏi (`View::batch`). Mỗi node làm đúng cùng một lượng
  việc dù lịch chạy thế nào.
- **Trạng thái.** Xây xong (đã đo 60 nghìn node lạnh ở 15 ms khi máy tải nhẹ). Song song kiểu ADR-0039 đang xây.
- **Nguồn.** [ADR-0014](adr/0014-layout-runs-on-a-retained-tree-in-parallel-islands.md),
  [ADR-0039](adr/0039-a-parent-runs-in-parallel-only-the-questions-it-asks.md).

### 2.2 Layout có kiểu, một lượt
- **Bài toán.** Mỗi con của `row`/`column` chỉ được đo một lần (flex kiểu CSS đo tới năm lần), mà pixel vẫn giữ
  nguyên so với verdict.
- **Cách giải.** `row`, `column`, `stack`, `grid`, `wrap` là container riêng. Con nhận slot qua `Lay` (`fixed`,
  `hug`, `fit`, `fill`, `spacer`, `overlay`). Constraint đi xuống, kích thước đi lên. Mỗi node đo tối đa hai lần và
  layout một lần. CSS (`flex()`, grid, block) chỉ dùng ở chỗ thật sự cần.
- **Trạng thái.** Đang xây (M12). GATE từng no-go vì overflow, đã tách thành ADR-0042.
- **Nguồn.** [ADR-0027](adr/0027-a-typed-container-lays-out-in-one-pass.md),
  [ADR-0042](adr/0042-overflow-is-not-a-layout-answer.md).

### 2.3 Pixel: layout theo phân số, snap khi paint
- **Bài toán.** Cạnh phải sắc khi đứng yên nhưng không được giật khi zoom hay khi chạy animation scale.
- **Cách giải.** Layout dùng số thực. Snap theo pixel thiết bị chỉ khi transform là tịnh tiến nhân scale màn hình.
  Khi zoom, xoay hoặc skew thì không snap, và chữ được vẽ bằng đường cong.
- **Trạng thái.** Xây xong. Lỗi snap clip khi có transform vẫn mở (ADR-0031).
- **Nguồn.** [ADR-0006](adr/0006-gui-lays-out-in-fractions-and-snaps-at-paint.md),
  [ADR-0020](adr/0020-gui-snaps-to-pixels-only-under-translation-and-scale.md).

### 2.4 Sticky không đi qua layout
- **Cách giải.** Layout ghi ràng buộc trong hệ tọa độ nội dung của scroller. Compositor áp độ dịch chuyển
  lên transform theo offset đang hiển thị. Bộ kiểm chứng dựng lại ràng buộc từ các hộp layout.
- **Trạng thái.** Đề xuất, chờ xác minh vòng 2 của GUI-STICKY.
- **Nguồn.** [ADR-0045](adr/0045-sticky-is-a-scroll-constraint-the-compositor-applies.md).

---

## 3. List, bảng và chart cực lớn

### 3.1 List hàng triệu dòng ở tốc độ màn hình
- **Bài toán.** List 1 triệu và 10 triệu dòng cao khác nhau, cuộn nhanh và kéo thumb, mọi frame ≤ 8,33 ms (120 Hz).
  Bộ nhớ (ngoài dữ liệu) tỉ lệ với số dòng đang hiện. Cuộn qua ranh giới một dòng chỉ chạm node của dòng vào, dòng ra
  và cha của chúng.
- **Chỗ khó.** Các list ảo hiện có hoặc giả định chiều cao cố định, hoặc phải đo lại khi chiều cao thật lệch với
  chiều cao ước tính, nên thumb nhảy. Xem frontiers §7.1.
- **Cách giải.** Một cửa sổ list nằm trong engine, có generator seed riêng và referee so với dựng lạnh. Score chặn
  mọi "việc theo từng dòng" (R6).
- **Trạng thái.** Đang xây. `score.py --measure` gate `setups`/`unmounts`/`bindings` mỗi tương tác.
- **Nguồn.** `crates/gui/src/list/`, [frontiers §7](research-2026-11-23-frontiers.md).

### 3.2 Chart trăm triệu điểm, canvas trăm nghìn path
- **Bài toán.** Pan/zoom chart đường 100 triệu điểm ở 4K với 120 Hz, GPU ≤ 2 ms, CPU ≤ 0,5 ms. Stream 1 triệu điểm
  mỗi giây.
- **Cách giải.** Dữ liệu nằm trong trang GPU, gọi là GPU data chunk. Trục x lưu bằng `i64` tách đôi, tính tương đối
  so với khung nhìn. Giảm mẫu M4 theo từng cột pixel từ một pyramid min/max 64 nhánh. Mỗi cột pixel vẽ đúng một quad.
- **Trạng thái.** Xây xong (M6). Chart 4K đo được GPU p50 1,2–1,4 ms, CPU p50 0,48–0,52 ms. Kéo giữa 100 nghìn path:
  CPU max 7,8 ms, chỉ raster lại 5 tile.
- **Nguồn.** [ADR-0018](adr/0018-gpu-data-chunks-carry-charts-and-canvases.md),
  [ADR-0017](adr/0017-paths-are-rasterized-on-the-gpu.md).

---

## 4. Paint, GPU, thread và độ trễ

### 4.1 Chỉ vẽ trên GPU
- **Bài toán.** Một renderer duy nhất (wgpu) phải vẽ gradient, mask, filter, bóng, glyph, icon, ảnh và path.
- **Cách giải.** Ghi lại một `Scene`, vẽ bằng một uber-shader kiểu GPUI. Path được raster bằng rasterizer diện tích
  chính xác của ta trên tile 16×16: flatten bằng compute, mở rộng nét theo Levien–Uguray, rồi binning, với chặn trên
  tính ở CPU nên không bao giờ tràn và không cần readback. Renderer CPU đã bị bỏ. CI dùng lavapipe.
- **Trạng thái.** Xây xong. Lỗi coverage khi kết hợp fill rule với clip vẫn mở (ADR-0031, M15).
- **Nguồn.** [ADR-0011](adr/0011-gui-paints-a-scene-on-the-gpu.md), [ADR-0017](adr/0017-paths-are-rasterized-on-the-gpu.md),
  [ADR-0031](adr/0031-path-coverage-is-the-area-of-the-filled-and-clipped-region.md).

### 4.2 Frame đứng yên không làm gì
- **Bài toán.** Một frame không có gì đổi phải có 0 render, 0 layout, 0 chunk ghi lại, không submit GPU và 0 byte
  cấp phát. Khi damage rỗng thì không present.
- **Cách giải.** Dùng property tree (transform, clip, effect, scroll) và chunk giữ lại qua frame. Invalidation có bậc
  `NeedsLayout` > `NeedsPaint` > `NeedsProperty` (+ `NeedsChunk`). Chỉ ghi lại những gì change log của frame nêu tên.
  Đề xuất: mỗi entry của frame có một slot ổn định, có generation.
- **Trạng thái.** Xây xong ở M5. Đang làm lại mục frame theo ADR-0046 (issue 176, 249).
- **Nguồn.** [ADR-0016](adr/0016-paint-goes-through-property-trees-and-retained-chunks.md),
  [ADR-0046](adr/0046-frame-entries-are-addressed-by-stable-slot.md).

### 4.3 Ba thread, nhịp theo lúc present
- **Bài toán.** Khi UI thread bận 50 ms, scroll và animation vẫn phải chạy 120 Hz.
- **Cách giải.** Platform thread lo winit, AccessKit, IME. UI thread lo reactive, layout và ghi paint. Render thread
  lo wgpu, chunk, scroll, fling và animation transform/opacity. Mọi input đi qua render thread (một producer, như
  input thread của Chromium). Scroll được sắp theo những gì UI đã thấy (synced scroll offset).
- **Trạng thái.** Xây xong. Mất 9 vòng review mới chốt được thứ tự scroll (ADR-0032 → 0033).
- **Nguồn.** [ADR-0015](adr/0015-gui-runs-on-three-threads-timed-by-presentation.md),
  [ADR-0032](adr/0032-scroll-is-ordered-by-what-the-ui-has-seen.md),
  [ADR-0033](adr/0033-all-input-goes-through-the-render-thread.md).

### 4.3.1 Kéo đổi kích thước cửa sổ

- **Bài toán.** AppKit co giãn drawable cũ giữa các frame khi người dùng kéo mép cửa sổ.
- **Cách giải.** Render thread đợi frame đã layout theo đúng kích thước và scale mới. macOS present trong
  transaction của AppKit, Windows dùng DX12 DirectComposition. Hết thời hạn, canvas cũ giữ nguyên tỉ lệ
  và neo ở góc trên bên trái. X11 giữ pixel theo bit gravity, với giới hạn đồng bộ compositor của winit.
- **Trạng thái.** Đang kiểm tra bản triển khai trên macOS và mô hình cửa sổ giả lập.
  [ADR-0049](adr/0049-live-resize-presents-the-frame-laid-out-at-the-window-size.md)

### 4.4 Ranh giới OS duy nhất được dùng `unsafe`
- **Bài toán.** Cần thời điểm present thật và display link của hệ điều hành, mà các binding đó buộc phải dùng
  `unsafe`.
- **Cách giải.** Chỉ crate `gui-display` được chứa `unsafe`. Mỗi chỗ là một hàm làm một thao tác, có comment
  `SAFETY`, được `tests/sites.rs` kiểm, và mọi thay đổi qua review Codex.
- **Trạng thái.** Xây xong backend macOS và X11 (X11 chưa từng chạy). Wayland và Windows còn mở.
- **Nguồn.** [ADR-0029](adr/0029-one-crate-holds-the-os-display-boundary.md).

### 4.5 Độ trễ input → pixel một frame
- **Bài toán.** Kéo và gõ phím hiện đang trễ 2 frame. Mục tiêu là 1 frame, và đi xa hơn bằng cách vẽ trước theo
  công thức.
- **Trạng thái.** Mở (M16/M17). Xem [frontiers §3](research-2026-11-23-frontiers.md).

---

## 5. Chữ

### 5.1 Chữ khớp Blink
- **Bài toán.** Chữ phải khớp Chrome tới pixel để verdict so được: baseline, half-leading, cách ngắt dòng `pretty`,
  min-content.
- **Cách giải.** Shape bằng Parley và fontique (ICU break, bidi, inline box, fallback của nền tảng). Phần raster do
  `gui` tự làm (Slug, dual-source blending). Đo chữ làm tròn lên 1/64 px.
- **Trạng thái.** Xây xong.
- **Nguồn.** [ADR-0005](adr/0005-gui-sets-text-as-blink-does.md),
  [ADR-0019](adr/0019-text-is-shaped-by-parley-and-rasterized-by-gui.md).

### 5.2 Sửa chữ, IME và grapheme
- **Bài toán.** Con trỏ không được rơi vào giữa một grapheme khi chữ bị biến đổi (ví dụ uppercase `ß` → `SS`).
  Một run AccessKit có giới hạn độ dài không được cắt đôi một ký tự.
- **Trạng thái.** Xây xong. Failure class 32.
- **Nguồn.** [ADR-0009](adr/0009-gui-speaks-to-input-methods-and-assistive-technology.md),
  `research-2026-12-03-gui-textcase.md`.

### 5.3 Span có hành vi là một node
- **Đề xuất.** Span có click, hover, focus hoặc layer được neo vào sẽ có một node chỉ mang hành vi, đặt lên các mảnh
  line-box của nó. [ADR-0044](adr/0044-a-span-that-acts-is-a-node-over-its-text.md).

---

## 6. Accessibility và agent

### 6.1 AccessKit chỉ gửi phần đổi
- **Bài toán.** Một node đổi thì chỉ gửi node đó (thêm cha nếu danh sách con đổi), không gửi cả cây.
- **Cách giải.** Giữ input a11y của từng node. Scroll chỉ gửi transform của container. Id dựa trên đường đi của node
  nên ổn định qua các lần dựng lại.
- **Danh sách ảo có nhóm (D278).** Cây AccessKit giữ tiêu đề cùng các hàng đang được dựng trong mỗi nhóm.
  Mã nhóm dựa trên khoá của tiêu đề. Vị trí của lựa chọn vẫn tính trên toàn danh sách và được gửi theo chỉ số từ 0.
- **Trạng thái.** Xây xong. Còn mở phần đóng góp adapter và kiểm tra tay bằng screen reader.
- **Nguồn.** [ADR-0021](adr/0021-accessibility-sends-only-what-changed.md).

### 6.2 App để AI agent vận hành
- **Bài toán.** Agent cần danh tính ổn định, hành động an toàn và thông tin vượt quá những gì accessibility cung cấp.
- **Trạng thái.** Có MCP tích hợp, tắt cho tới khi người dùng đồng ý, và devtools dạng dòng lệnh
  ([ADR-0010](adr/0010-gui-is-debugged-from-the-command-line.md)). Thiết kế đầy đủ còn mở,
  [frontiers §5](research-2026-11-23-frontiers.md).

---

## 7. Hành vi, layer và focus

### 7.1 Engine giữ layer stack và focus scope
- **Bài toán.** Modal, popover, menu lồng nhau phải đóng đúng thứ tự, có veto, và trả focus về đúng chỗ.
- **Cách giải.** `Div::layer(Layer)` khai báo owner, `modal`, `DismissPolicy` và `on_dismiss`. `on_dismiss` trả
  `Close` hoặc `Veto` với một `DismissReason` có kiểu. Select ngủ trên một node: được layout nhưng không đặt lên màn
  hình khi đóng.
- **Trạng thái.** Xây xong (S6a).
- **Nguồn.** [ADR-0024](adr/0024-the-engine-keeps-the-layer-stack-and-focus-scopes.md),
  [ADR-0037](adr/0037-the-slice-select-sleeps-on-one-node-and-run-once-shares-the-mount-until-k8.md).

### 7.2 Mỗi mối quan tâm một luật
- **Bài toán.** Primitive chỉ giữ hành vi, không giữ style. Controlled/uncontrolled, trạng thái disabled, keymap RTL:
  mỗi thứ có đúng một luật.
- **Trạng thái.** Xây xong (S6b). [ADR-0025](adr/0025-primitives-hold-behaviour-in-one-rule-per-concern.md).

### 7.3 Style là giá trị có kiểu, không phải CSS
- **Bài toán.** Có 8 style shadcn, mỗi style ≥ 99/100 so với React trong Chrome. Đổi style, theme hoặc sáng/tối
  không chạy lại render nào.
- **Cách giải.** Style là một giá trị component đọc, giống `MaterialTheme` của Compose. Ta port giá trị của shadcn
  chứ không port cơ chế CSS (cascade, `@apply`, kế thừa).
- **Trạng thái.** Xây xong một phần (sóng A–C; S8, S9 còn lại).
- **Nguồn.** [ADR-0022](adr/0022-a-style-is-a-typed-value-components-read.md),
  [ADR-0043](adr/0043-shared-style-presets.md).

---

## 8. Kiểm chứng: tăng dần chứng minh được

### 8.1 Mỗi bước bằng một lần dựng lạnh
- **Bài toán.** Một bug tăng dần (bỏ sót một lần ghi, giữ một giá trị cũ) không được lọt qua bất kỳ scenario nào.
- **Chỗ khó.** Referee hay dùng chung đường code với đường live nên lặp lại đúng bug đó (failure class 11).
- **Cách giải.** Cold check (`GUI_COLD_CHECK=1`) dựng lại frame trong một fork: không chạy handler, effect hay
  timer, và từ chối mọi lần ghi vào signal live. Một biến thể bị cố tình làm hỏng phải chứng minh referee bắt được
  bug. Mỗi vùng engine có một generator seed tạo thay đổi ngẫu nhiên và so từng bước.
- **Trạng thái.** Xây xong. Có đề xuất dựng lại mọi mount trong fork (ADR-0041, dời tới K8).
- **Nguồn.** [ADR-0028](adr/0028-a-frame-can-fork-in-release.md),
  [ADR-0034](adr/0034-a-check-switches-worlds-without-running-app-code.md),
  [ADR-0041](adr/0041-a-cold-frame-rebuilds-every-mount-with-its-state-adopted.md),
  [frontiers §6](research-2026-11-23-frontiers.md).

### 8.2 Frame rẽ nhánh trong bản release
- **Bài toán.** Fork phải có trong release, không chỉ ở debug, và không tốn thêm gì trên frame thường. Mọi tác dụng
  ra ngoài đi qua outbox.
- **Trạng thái.** F1 xây xong. F2–F4 đang chờ (M13).
- **Nguồn.** [ADR-0028](adr/0028-a-frame-can-fork-in-release.md).

### 8.3 Số đo tất định thay cho thời gian
- **Bài toán.** Phải phát hiện regression hiệu năng ngay cả khi máy đang bận.
- **Cách giải.** Đếm số lần (`setups`, `unmounts`, `bindings`) cho mỗi tương tác qua `score.py --measure`. Số đếm
  tăng là REGRESS và chặn merge. Thời gian bench chỉ ghi lại, chưa gate. Heap được đếm theo từng thread.
- **Nguồn.** [ADR-0023](adr/0023-gui-verifies-itself-by-thread-seed-and-phase.md),
  [ADR-0008](adr/0008-gui-measures-every-frame-and-holds-what-the-screen-shows.md),
  [release standard](release-standard.md).

### 8.4 Danh mục lớp lỗi
- 33 lớp bug mà review tìm thấy trong code đã qua test của chính tác giả. Mỗi task engine đi qua các
  lớp nó chạm tới và nói từ code vì sao lớp đó vẫn đúng; chỉ viết test khi đọc code không đủ kết luận (D535).
  [failure-classes.md](failure-classes.md).

---

## 9. Tất định và chạy lại

### 9.1 Thời gian và ngẫu nhiên đi qua một cửa
- Mọi lần đọc thời gian và số ngẫu nhiên đi qua `gui::clock` và `gui::random`. Lint chặn mọi cách gọi khác, kể cả qua
  alias, import anh em, đường dẫn tương đối và macro (failure class 14).

### 9.2 Báo cáo từ thực địa chạy lại thành test
- **Bài toán.** Một panic, treo hay input chậm ở máy người dùng phải chạy lại được, giống hệt, thành một test.
- **Cách giải.** App tự chọn bật ghi: một log văn bản cục bộ gồm input log v3, seed, digest của từng frame và các
  dòng sự cố. Chữ người dùng gõ được che mặc định, và log không bao giờ bị gửi đi.
- **Trạng thái.** Đang xây (FIELD-REC, FIELD-REPLAY). Các lớp lỗi 20–25 sinh ra từ task này.
- **Nguồn.** [ADR-0040](adr/0040-field-reports-replay-into-tests.md), [frontiers §4](research-2026-11-23-frontiers.md).

---

## 10. Bài toán còn mở (chưa ai giải)

| Bài toán | Trạng thái | Nguồn |
|---|---|---|
| Vẽ trước theo công thức để đạt độ trễ dưới một frame | mở | [frontiers §3](research-2026-11-23-frontiers.md) |
| Chạy lại toàn bộ app tất định, kể cả GPU khác máy, thu nhỏ và bisect | một phần (ADR-0040) | [frontiers §4](research-2026-11-23-frontiers.md) |
| App do AI agent vận hành an toàn | mở | [frontiers §5](research-2026-11-23-frontiers.md) |
| Tính tăng dần chứng minh được | một phần (cold check, generator) | [frontiers §6](research-2026-11-23-frontiers.md) |
| Trial: xem trước một input trong fork rồi phát lại thật | đề xuất, 11 bài toán con | [ADR-0030](adr/0030-a-trial-previews-an-input.md) |
| Coverage path đúng với fill rule cộng clip | đề xuất, đã tái hiện lỗi | [ADR-0031](adr/0031-path-coverage-is-the-area-of-the-filled-and-clipped-region.md) |
| `gui` chạy trong trình duyệt trên WebGPU | đề xuất, để sau release | [ADR-0047](adr/0047-gui-runs-in-a-browser-on-webgpu.md) |

## Bảng mục tiêu số

Bảng đầy đủ (hôm nay so với mục tiêu) nằm ở [plan §2](plan-2026-11-21.md#2-mục-tiêu-tổng). Tiêu chí phát hành
nằm ở [release-standard.md](release-standard.md).
