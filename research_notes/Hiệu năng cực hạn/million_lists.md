# List và table triệu dòng trong `gui`

Mục tiêu: `gui` hiển thị list và table có từ 1.000.000 dòng trở lên. Dòng cao khác nhau, dữ liệu có key, có sort,
filter, selection, điều hướng bằng bàn phím và accessibility. Scroll và fling phải mượt ở 120 Hz (8,33 ms mỗi frame).
Chi phí mỗi frame gần như không đổi, không phụ thuộc số dòng.

Ghi chú này dùng làm đầu vào cho mục 11 của `docs/research-2026-11-21.md`. Nó dựa trên mục 4 (component, scheduling),
mục 5 (layout trên cây giữ lại, implement trait của Taffy) và mục 6.7 (property tree, paint chunk).

Nguồn đã đọc (mọi trích dẫn `file:line` trỏ vào `references/`):

- Zed GPUI: `references/zed/crates/gpui/src/elements/list.rs`, `uniform_list.rs`, `references/zed/crates/sum_tree`
  (đã thêm vào sparse checkout). Commit `a68d67e`, 2026-11-20.
- Flutter: `references/flutter/packages/flutter/lib/src/{rendering,widgets,semantics}` (đã thêm `widgets`, `semantics`
  vào sparse checkout).
- Jetpack Compose: `references/androidx` (sparse clone mới, chỉ `compose/foundation/.../lazy`). Dưới đây viết tắt
  `lazy/` = `references/androidx/compose/foundation/foundation/src/commonMain/kotlin/androidx/compose/foundation/lazy/`.
- Masonry: `references/xilem/masonry/src/widgets/virtual_scroll.rs`.
- AccessKit: `references/accesskit`.
- Chromium (`scroll_anchor.cc`, `layout_unit.h`, `display_lock_context.cc`), TanStack Virtual, AG Grid, SlickGrid: đọc
  trên web ngày 2026-11-21, số dòng theo nhánh `main` hôm đó. Chỗ nào không đọc được mã nguồn thì ghi "chưa kiểm chứng".

---

## 1. Kết luận

1. **Vị trí scroll là một anchor `(key, index, offset trong dòng)`, không phải một toạ độ tuyệt đối.** Compose
   (`lazy/LazyListScrollPosition.kt:32-36`), Zed (`list.rs:1448-1453`) và Masonry (`virtual_scroll.rs:204, 339-341`)
   đều làm vậy. Nhờ đó toạ độ trong cây layout luôn nhỏ, f32 đủ chính xác, và scroll anchoring kiểu Chromium có sẵn:
   dòng phía trên đổi chiều cao thì nội dung đang nhìn không nhảy.
2. **Chiều cao của mọi dòng nằm trong một B+ tree có summary, lá nén theo run.** Chiều cao lưu bằng số nguyên 1/64 px
   (như `LayoutUnit` của Blink), tổng dùng `u64`. Tra index → offset, offset → index, sửa một dòng, splice đều là
   O(log n). Một list 1M dòng chưa đo chỉ là một run, tạo trong O(1). List cao đều là trường hợp đặc biệt của cùng cấu
   trúc, nên không cần `uniform_list` riêng.
3. **Dòng chưa đo dùng ước lượng theo content type**, tính từ summary trong O(1). Đổi ước lượng không phải dựng lại
   cây. Cả Zed (chiều cao 0 cho dòng chưa đo, `list.rs:1679-1683`) lẫn Masonry (xoá model mỗi lần layout,
   `virtual_scroll.rs:718`) đều làm kém hơn chỗ này.
4. **Virtual list là một node trong cây layout, có thuật toán layout riêng.** Với Taffy nó là một scroll container có
   kích thước do cha quyết định. Mỗi dòng được materialize là một ranh giới layout riêng (rộng chặt, cao theo nội
   dung), với toạ độ f32 tính từ một gốc cục bộ gần viewport. Không toạ độ f32 nào vượt quá vài nghìn px.
5. **Dữ liệu là snapshot bất biến có version cộng nhật ký thao tác** (`Splice`, `Update`, `Reset`). Không có signal
   cho từng item. Sort và filter tạo ra một view (hoán vị) chạy trên worker thread, trả về qua `mailbox` kèm version
   nguồn. Thay đổi nhỏ được áp tăng dần trên UI thread. Diff theo key chỉ chạy trên cửa sổ đang hiện.
6. **Selection là tập khoảng (range set) trong không gian index của view**, có cờ "chọn tất cả trừ". Splice dịch
   khoảng trong O(log r). Khi view đổi thì worker dịch selection cùng lúc với hoán vị mới.
7. **Dòng ra khỏi cửa sổ được đưa vào pool theo content type** (Compose giữ 7 slot mỗi type,
   `lazy/layout/LazyLayout.kt:148-175`). Dòng mới dùng lại cây node và paint resource từ pool, nhưng chạy `setup` mới,
   nên state của dòng không bao giờ bị lẫn giữa các item.
8. **Prefetch có ngân sách**: trung bình trượt thời gian dựng một dòng theo content type, chỉ làm khi phần còn lại
   của frame đủ chỗ (Compose, `lazy/layout/LazyLayoutPrefetchState.kt:342-411, 565-572`). Đơn vị không chia nhỏ được
   là một dòng. Shaping text của dòng sắp vào được làm song song trên worker.
9. **Accessibility**: cây AccessKit chỉ có các dòng đã materialize cộng dòng đang focus (luôn được giữ). Container
   mang `size_of_set` và `row_count`, mỗi dòng mang `position_in_set` và `row_index`. Hôm nay adapter của AccessKit
   chỉ chuyển `size_of_set`/`position_in_set` ra hệ điều hành; `row_count`/`row_index` không adapter nào đọc. Mình
   đóng góp phần table/grid và virtualization cho AccessKit thượng nguồn.

---

## 2. Các hệ thống tham chiếu

### 2.1 Zed GPUI

**`list.rs` (dòng cao khác nhau)**

- State là `SumTree<ListItem>` (`list.rs:62-75`). Item là `Unmeasured { size_hint, focus_handle }` hoặc
  `Measured { size, focus_handle }` (`:230-240`).
- Summary gồm `count`, `rendered_count`, `unrendered_count`, `height`, `has_focus_handles`, `has_unknown_height`
  (`:291-299`). Có hai dimension để seek: `Count` và `Height` (`:1714-1746`).
- **Anchor**: `ListOffset { item_ix, offset_in_item }` (`:1448-1453`), giữ trong `ScrollAnchor` cùng một
  `PendingScroll` tuyệt đối hoặc theo tỉ lệ (`:78-95`).
- **Scroll**: `scroll()` đổi anchor sang pixel tuyệt đối (`scroll_top`, `:941-948`), trừ delta, rồi dùng
  `find(Height)` đổi ngược về `(index, offset)` (`:867-924`). Mỗi lần scroll là hai lần seek O(log n).
- **Layout** (`layout_items`, `:1036-1268`):
  - Đi xuôi từ anchor, render và đo từng dòng tới khi lấp đầy viewport cộng `overdraw` (`:1077-1131`). Dòng trong
    vùng overdraw đã đo thì không render lại (`:1086-1090`).
  - Không lấp đầy thì đi ngược lên trên (`:1137-1191`).
  - Đo thêm các dòng trong overdraw phía trên (`:1198-1222`).
  - Ghép khoảng vừa đo vào cây bằng `slice` + `extend` + `append` (`:1224-1230`): O(log n + k).
  - Dòng đang focus nằm ngoài màn hình vẫn được render, tìm qua `filter` theo `has_focus_handles` (`:1248-1265`).
- **Đo lại**: `remeasure_items(range)` thay các dòng bằng `Unmeasured` nhưng giữ `size_hint` (`:410-461`). Anchor
  nằm trong khoảng đó thì giữ offset tuyệt đối hoặc theo tỉ lệ trong dòng (`:418-440`).
- **Splice**: `splice_focusable` dịch `item_ix` của anchor khi khoảng bị thay nằm phía trên (`:497-538`). Anchor nằm
  trong khoảng bị thay thì nhảy về đầu khoảng.
- **Scrollbar**: chiều cao nội dung là tổng chiều cao đã biết. Lúc kéo thì đóng băng chiều cao từ lúc bắt đầu kéo
  (`scrollbar_drag_start_height`, `:847-853`, `:1389-1433`).
- **Điểm yếu cho 1M dòng**:
  - Dòng chưa đo và không có hint đóng góp chiều cao 0 (`:1679-1683`). Scrollbar chỉ phản ánh phần đã đo.
  - `Pixels` là f32 (`geometry.rs:2767`). Tổng chiều cao trong summary là f32, nên với 32M px bước nhỏ nhất là 2 px
    và sai số cộng dồn tăng theo số node.
  - GPUI là immediate mode: mỗi frame render lại mọi dòng nhìn thấy (`:1094`).

**`uniform_list.rs` (dòng cao bằng nhau)**

- Đo một dòng (`item_to_measure_index`, `:60, :617-619`), rồi `content_height = item_height * item_count` (`:367,
  :397`).
- Khoảng nhìn thấy tính trong f64: `floor((scroll_top - padding) / item_height)` (`:474-483`), vị trí dòng là
  `item_height_f64 * ix - scroll_top` (`:498`). Nhưng `scroll_offset` được lưu dưới dạng `Pixels` f32 trước khi đổi
  sang f64, nên phần f64 không cứu được độ chính xác.

**`sum_tree`**

- B+ tree copy-on-write: `SumTree<T>(Arc<Node<T>>)` (`sum_tree.rs:213`), `TREE_BASE = 6` nên mỗi node có tối đa 12 con
  (`:16-18`, `:209`). Lá giữ `ArrayVec` item và summary (`cursor.rs:767-768`).
- `Summary` cộng dồn được (`sum_tree.rs:51-55`); `Dimension` là một hình chiếu của summary (`:95`); `SeekTarget` so
  sánh với dimension (`:122`). Cursor có `seek`, `slice`, `suffix`, `summary` (`cursor.rs:432`).
- Dựng song song bằng rayon (`sum_tree.rs:318-360`).
- Bài học: summary nhiều chiều (count, height, cờ "có focus") cho phép mọi truy vấn O(log n) trên một cây. Mình lấy ý
  này nhưng không cần copy-on-write qua `Arc`, vì cây chiều cao chỉ sống trên UI thread.

### 2.2 Flutter

- `RenderSliverList` không có bảng index → offset. Nó chỉ đi ra từ con đầu tiên còn sống, từng con một
  (`rendering/sliver_list.dart:46-340`). Nhảy N dòng là layout khoảng N dòng, và chúng sống tới lúc dọn rác cuối pass
  (`:262-296`).
- Offset các dòng phía trên được suy ngược từ con đầu tiên (`:124-169`). Khi suy ra offset âm hoặc thiếu dòng thì trả
  `scrollOffsetCorrection` (`:148, :155-161`); viewport `correctBy` rồi layout lại, tối đa
  `10 * childCount` vòng (`rendering/viewport.dart:1683, :1715-1762`; `widgets/scroll_position.dart:458-465`).
- Một dòng sống phía trên viewport (trong vùng cache) đổi chiều cao thì mọi dòng sau dịch theo: nội dung nhìn thấy
  **nhảy**. Flutter không có cơ chế giữ dòng nhìn thấy kiểu `overflow-anchor`.
- `RenderSliverFixedExtentList` tính thẳng `index * itemExtent` (`sliver_fixed_extent_list.dart:76-78`), dọn rác theo
  index trước khi tạo con (`:368-377`): nhảy O(1). `RenderSliverVariedExtentList` có prefix sum nhưng xoá cache mỗi lần
  layout (`:655-658`) nên vẫn O(index).
- Ước lượng chiều cao tổng: `trailing + trung bình * số còn lại` (`widgets/sliver.dart:1132-1147`).
- Mọi offset là `double` (f64): `SliverConstraints.scrollOffset` (`rendering/sliver.dart:331`), `layoutOffset`
  (`:1086`), `ScrollPosition._pixels` (`widgets/scroll_position.dart:236`).
- Cache extent mặc định 250 px mỗi phía (`rendering/viewport.dart:289`). "Prefetch" của Flutter chỉ là layout thật
  các con trong dải đó, không có prefetch bất đồng bộ.
- `SliverChildBuilderDelegate` bọc mỗi con trong `RepaintBoundary`, `IndexedSemantics`, `AutomaticKeepAlive`
  (`widgets/scroll_delegate.dart:547-574`). `findChildIndexCallback` tìm lại con theo key khi dữ liệu đổi thứ tự
  (`widgets/sliver.dart:1011-1036`).
- Semantics: container có `scrollChildCount` và `scrollIndex` (`widgets/scrollable.dart:1709-1757`). Con trong dải
  cache nhưng ngoài vùng vẽ được đánh dấu `hidden` (`rendering/object.dart:6847-6864`), nên trình đọc màn hình đi được
  sang dòng kế.

Bài học: lấy f64 cho offset tuyệt đối, toán index của list cao cố định, dọn rác trước khi tạo, semantics có dòng ẩn
trong dải cache. Không lấy cách đi từng dòng và cách sửa offset bằng vòng layout lại.

### 2.3 Jetpack Compose `LazyColumn`

- **Anchor**: `LazyListScrollPosition` chỉ giữ `index` và `scrollOffset`, đều là `Int`
  (`lazy/LazyListScrollPosition.kt:32-36`). Không có toạ độ tuyệt đối nào.
- **Measure** (`lazy/LazyListMeasure.kt:54`): bắt đầu từ offset của dòng đầu, trừ delta scroll (`:144-157`); offset
  âm thì đo ngược lên (`:188-193`); lấp đầy xuôi xuống (`:229-245`); hết dòng thì kéo ngược lại (`:254-272`).
- **Giữ vị trí theo key**: `updateScrollPositionIfTheFirstItemWasMoved` tìm key của dòng đầu cũ
  (`LazyListScrollPosition.kt:95-105`, `lazy/layout/LazyLayoutItemProvider.kt:94-109`). Bảng key → index chỉ dựng cho
  một cửa sổ trượt quanh dòng đầu: cửa sổ 30, thêm 100 mỗi phía (`lazy/layout/LazyLayoutNearestRangeState.kt:53-63`,
  `lazy/layout/LazyLayoutKeyIndexMap.kt:52-92`). Chèn hơn 100 dòng phía trên thì key rơi ra ngoài bảng và vị trí rơi về
  theo index.
- **Prefetch có ngân sách**:
  - `PrefetchMetrics` giữ trung bình trượt theo `contentType` cho từng bước: resume, pause, apply, measure
    (`lazy/layout/LazyLayoutPrefetchState.kt:342-398`). Công thức `cũ*3/4 + mới/4` (`:401-411`), lấy từ RecyclerView.
  - Chỉ chạy một bước nếu `available > average` (`:565-572`). Thời gian còn lại tính từ Choreographer:
    `nextFrameTime - now` (Android `PrefetchScheduler.android.kt:98-121, 355-369`).
  - Composition có thể dừng giữa chừng (`performPausableComposition`, `:731-768`).
- **Cache window**: `LazyLayoutCacheWindow` giữ item trước và sau theo Dp hoặc tỉ lệ viewport
  (`lazy/layout/LazyLayoutCacheWindow.kt:32-131`); item phía sau không bị huỷ ngay.
- **Tái dùng item**: tối đa 7 slot mỗi `contentType` (`lazy/layout/LazyLayout.kt:148-175`). Slot tái dùng giữ node
  layout nhưng quên state `remember`.
- **Accessibility và scrollbar không biết chiều cao tổng**: semantics dùng offset giả `index*500 + offset`, ghi chú
  rằng chỉ chính xác trong f32 khi có dưới ~16.000 item (`lazy/layout/LazyLayoutSemantics.kt:262-286`). Scrollbar
  desktop của JetBrains dùng `trung bình dòng đang hiện * số dòng`.

### 2.4 Chromium

- **Scroll anchoring** (`third_party/blink/renderer/core/layout/scroll_anchor.cc`):
  - Chọn anchor: ưu tiên phần tử đang focus có thể sửa, kết quả find-in-page; sau đó đi DOM tìm node nhìn thấy trọn,
    node nhìn thấy một phần thì đi vào con (`:364-398`, `:422-541`).
  - Trước layout lưu offset của anchor so với góc scroller (`NotifyBeforeLayout`, `:622-659`). Sau layout tính chênh
    lệch, làm tròn cả hai về pixel nguyên trước khi trừ (`ComputeAdjustment`, `:662-720`), rồi cộng vào scroll offset
    (`Adjust`, `:722-769`).
  - Bị tắt khi chính đường từ anchor tới scroller đổi vị trí/kích thước (CSS Scroll Anchoring §2.2.2), hoặc khi
    scroll offset bằng 0.
- **`content-visibility: auto`**: nội dung ngoài màn hình bỏ qua style, layout, paint; margin "gần viewport" là 150%
  (`display_lock_document_state.h:213`). Kích thước dùng `contain-intrinsic-size: auto` (kích thước đo lần cuối).
  Find-in-page, tab order, `scrollIntoView` và accessibility mở khoá nội dung trong 2 lifecycle
  (`display_lock_context.cc:396-427`).
- **Độ chính xác**:
  - `LayoutUnit = FixedPoint<6, int32_t>`, tức 1/64 px, tối đa khoảng 33.554.431 px (`layout_unit.h:91-95, :473`). Mọi
    phép đổi đều bão hoà chứ không tràn. Trang cao hơn thế thì các box bị dồn lại ở giá trị tối đa (chưa kiểm chứng
    triệu chứng thực tế).
  - Scroll offset là f32 (`gfx::Vector2dF`, `core/scroll/scroll_types.h:42`; cc dùng `gfx::PointF`,
    `cc/trees/property_tree.h:62-63`). Quá 16,7M px thì bước là 1 px, quá 33,5M px là 2 px.
  - Firefox: tối đa khoảng 17,9M px (`nscoord_MAX`, `gfx/src/nsCoord.h:29`).
  - Hệ quả: một list 1M dòng × 32 px = 32M px **đặt sát giới hạn của Chromium**. Grid web (AG Grid
    `rowContainerHeightService.ts:41-107`, SlickGrid `slick.grid.ts:6374-6400`) phải nén scrollbar để vượt giới hạn
    này. Mình không có giới hạn đó vì không dùng toạ độ tuyệt đối trong layout.

### 2.5 TanStack Virtual

- Vị trí là prefix sum trong `Float64Array`, dựng lại từ index bẩn nhỏ nhất (`index.ts:1700-1760, 2096-2098`): mỗi
  lần đổi là O(n − i), không phải O(log n).
- Kích thước = `cache.get(key) ?? estimateSize(index)` (`:269`), cache **theo key**.
- Quy tắc chỉnh scroll khi một dòng đổi kích thước (`resizeItem`, `:2031-2098`): lần đo đầu thì chỉnh nếu dòng bắt
  đầu phía trên scroll offset; đo lại thì chỉ chỉnh nếu dòng nằm trọn phía trên viewport và người dùng không đang scroll
  ngược; không chỉnh trong smooth scroll. Người dùng ghi đè được bằng `shouldAdjustScrollPositionOnItemSizeChange`.

### 2.6 Masonry `VirtualScroll`

- Dựa trên crate ngoài `understory_virtual_list` với `SparsePrefixSumExtentModel<f64>` (`virtual_scroll.rs:7, 189`).
- Anchor = `anchor_index: usize` + offset so với anchor (`:204, :339-341`). Trước khi đo lại thì lưu offset so với
  anchor, sau khi đo thì khôi phục (`:712, :742-745`): giữ nội dung nhìn thấy đứng yên, giống mình định làm.
- **Mỗi lần layout xoá sạch model chiều cao** (`:718`), chỉ đo các dòng đang có, rồi dùng trung bình của chúng làm
  chiều cao mặc định (`:719-733`). Không nhớ chiều cao của dòng đã rời cửa sổ.
- Xin dữ liệu bằng action `Fetch { old_active, target }` (`:57-88`), mỗi lần một yêu cầu (`:749-757`). Overscan một
  viewport phía trước, khoảng hai phía sau (`:740`).
- Hạn chế tự ghi trong doc (`:149-185`): mất focus khi scroll đi, không có scrollbar, hit test không dùng tìm kiếm nhị
  phân, accessibility cho list ảo "chưa thiết kế". `scroll_y` cho accessibility là `anchor_index * default_extent +
  offset` (`:852-861`); điều kiện `at_end` (`:871-877`) có vẻ bị đảo.

### 2.7 AccessKit

- Thuộc tính có sẵn, đều `usize`, đánh số từ 0 (khác ARIA): `row_count`, `column_count`, `row_index`,
  `column_index`, `size_of_set` (đặt trên container), `position_in_set` (`accesskit/src/lib.rs:2255-2317`).
  `active_descendant` (`:2075`). `scroll_y`, `scroll_y_min/max` là f64 (`:2210-2223`).
- Action: `ScrollUp/Down` với `ScrollUnit::{Item, Page}`, `ScrollIntoView`, `ScrollToPoint`, `SetScrollOffset`
  (`:315-334`, `:3275-3323`).
- **Không adapter nào đọc `row_count`/`row_index`/`column_*`**: grep `row_count` chỉ thấy định nghĩa ở `lib.rs:2260`.
  Windows chưa có `IGridProvider`/`ITableProvider` (`adapters/windows/src/node.rs:650` ghi `TODO: tables (#29)`) và
  không có `ItemContainerPattern`/`VirtualizedItemPattern`. macOS trả `accessibilityRows` chỉ gồm con hiện có
  (`adapters/macos/src/node.rs:1106-1119`). AT-SPI không có interface `Table`.
- Thứ đi tới hệ điều hành hôm nay: `size_of_set`/`position_in_set` (Windows `node.rs:682-693`, AT-SPI
  `atspi-common/src/node.rs:395-427`). `size_of_set` lớn hơn số con thực có vẫn hợp lệ, nên đây là cách duy nhất đang
  chạy để báo "list có 1M mục".
- ARIA (theo kiến thức, chưa kiểm chứng trong nguồn): `aria-rowcount` trên grid (−1 nếu chưa biết),
  `aria-rowindex` từ 1 trên mỗi dòng đã render; focus bằng roving tabindex hoặc `aria-activedescendant`, cả hai đều yêu
  cầu dòng đang active phải tồn tại.

---

## 3. Độ chính xác của toạ độ

### 3.1 Vấn đề

f32 có 24 bit mantissa. Từ 2^24 = 16.777.216 px trở lên, khoảng cách giữa hai số f32 liên tiếp là 2 px; từ 2^25 là
4 px.

| List | Chiều cao | Bước f32 tại cuối list |
| --- | --- | --- |
| 100k × 32 px | 3,2M px | 0,25 px |
| 1M × 32 px | 32M px | 2 px |
| 10M × 32 px | 320M px | 32 px |
| 100M × 24 px | 2,4G px | 256 px |

Nếu scroll offset hay vị trí dòng là f32 tuyệt đối, thì ở cuối list 1M dòng, scroll bằng touchpad (delta nhỏ hơn 1 px)
bị nuốt mất, dòng rung khi vẽ, và tổng chiều cao cộng dồn trong cây lệch dần. Taffy dùng f32 cho mọi kích thước và
vị trí, nên không thể đưa 1M dòng vào cây Taffy dưới dạng con.

### 3.2 Cách các hệ thống giải

| Hệ thống | Cách |
| --- | --- |
| Compose | Anchor `(Int index, Int offset)`; không có toạ độ tuyệt đối. Semantics dùng số giả |
| Zed `list` | Anchor `(usize, f32)`, nhưng tổng chiều cao và scroll trung gian là f32 tuyệt đối |
| Flutter | Mọi thứ là f64 (chính xác tới 2^53 px), nhưng vẫn là toạ độ tuyệt đối |
| Chromium | Layout bão hoà ở 33,5M px; scroll f32 |
| Masonry | Offset tuyệt đối f64, anchor `usize` |
| AG Grid, SlickGrid | Nén scrollbar (chia trang, hệ số "jumpiness") để lách giới hạn chiều cao của trình duyệt |

### 3.3 Thiết kế của mình

Ba tầng, mỗi tầng một kiểu số:

1. **Nguồn sự thật về vị trí: anchor.** `ListAnchor { key, index: u64, offset: Fixed }`, với `Fixed` là số nguyên
   1/64 px. `offset` luôn nằm trong `[0, height(index))`. Không bao giờ mất chính xác dù list dài bao nhiêu.
2. **Chiều cao và tổng: số nguyên.** Mỗi dòng cao `u32` theo 1/64 px (tối đa 67M px một dòng). Summary dùng `u64`
   (tối đa khoảng 2,9 × 10^17 px). Phép cộng nguyên có tính kết hợp, nên kết quả cộng trong cây luôn đúng như cộng một
   mảng, không lệch theo thứ tự cộng. Đây là điều kiện để test "tăng dần bằng dựng lạnh" so khớp tuyệt đối. Lượng tử
   1/64 px khớp với `LayoutUnit` của Blink; ADR-0006 (layout theo phân số, snap khi paint) vẫn giữ, vì vị trí cuối cùng
   vẫn được snap khi paint.
3. **Toạ độ trong cây layout và scene: f32 cục bộ.** Các dòng đã materialize được đặt so với một **gốc cửa sổ** (đầu
   dòng `base`, xem mục 5.4). Mọi giá trị f32 nằm trong khoảng chiều cao của cửa sổ (viewport + overscan, cỡ vài nghìn
   px). Scroll transform trong property tree là `-(offset của anchor so với base)`, cũng nhỏ.

Toạ độ tuyệt đối f64 chỉ được tính khi cần cho bên ngoài: vị trí thumb của scrollbar, `scroll_y` của AccessKit, API
`scroll_offset()` cho người dùng. Nó luôn được suy ra từ anchor, không bao giờ được lưu lại rồi đổi ngược.

Kiểm tra: debug assert mọi toạ độ f32 trong cây con của virtual list có trị tuyệt đối nhỏ hơn 2^20 px.

---

## 4. Cấu trúc dữ liệu

### 4.1 `ExtentTree`: chiều cao của mọi dòng

B+ tree trong arena `Vec` + free list (không `unsafe`, không `Arc`), chỉ sống trên UI thread.

```rust
/// Chiều cao 1/64 px.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Fixed(u32);

/// Một run các dòng liền nhau có cùng trạng thái chiều cao.
enum Run {
    /// `len` dòng chưa đo, thuộc content type `ty`: dùng ước lượng của type.
    Estimated { len: u32, ty: TypeIx },
    /// `len` dòng đo được cùng chiều cao (list cao đều là một run).
    Uniform { len: u32, height: Fixed, stale: bool },
    /// Các dòng đo được, mỗi dòng một chiều cao (tối đa LEAF_CAP).
    Dense { heights: Box<[Fixed]>, stale_mask: ... },
}

#[derive(Clone, Copy, Default)]
struct Summary {
    count: u64,
    measured: u64,                 // tổng chiều cao đã đo (1/64 px)
    estimated: [u32; MAX_TYPES],   // số dòng chưa đo theo content type (MAX_TYPES nhỏ, ví dụ 8)
    stale: u32,                    // số dòng đo ở chiều rộng cũ
}
```

- **Chiều cao của một khoảng** = `measured + Σ estimated[t] * estimate[t]`. `estimate[t]` nằm ngoài cây (trung bình
  trượt theo type, hoặc giá trị người dùng cho). Đổi ước lượng là O(1), không chạm vào cây.
- **Truy vấn**, đều O(log n):
  - `offset_of(index) -> u64` (prefix theo `count`).
  - `index_at(offset) -> (index, offset trong dòng)` (seek theo chiều cao, tính ước lượng tại từng node).
  - `height(index)`.
  - `set_height(index, h)`: tách run nếu cần, gộp run kề nhau bằng nhau.
  - `splice(range, new_len, ty)`: chèn dòng mới là một run `Estimated`.
  - `total() -> u64`: summary gốc.
- **Duyệt tuần tự**: cursor đi xuôi hoặc ngược O(1) mỗi bước (amortized), dùng khi lấp cửa sổ.
- **Bộ nhớ**: tỉ lệ với số dòng đã đo, không phải số dòng. List 1M dòng chưa đo là một run. Đo hết 1M dòng cao khác
  nhau thì khoảng 4 MB (`u32` mỗi dòng) cộng node trong.
- **Khi chiều rộng list đổi** (resize cửa sổ, đổi cột): chiều cao đã đo có thể sai vì text ngắt dòng lại. Mình không
  xoá chúng (Masonry xoá, `virtual_scroll.rs:718`) mà tăng `width_generation`. Run có generation cũ được tính là
  `stale`: vẫn dùng làm ước lượng (gần đúng hơn trung bình nhiều, như `size_hint` của Zed, `list.rs:241-269`), và được
  đo lại khi materialize. Đổi generation là O(1).
- **List cao đều** (Flutter `itemExtent`, Zed `uniform_list`): một run `Uniform` duy nhất. Mọi phép tính rút về
  `index * height`, O(1). Không cần element riêng.

Lựa chọn khác đã cân nhắc:

| Cấu trúc | Vì sao không |
| --- | --- |
| Mảng prefix sum (TanStack, Flutter varied extent) | Sửa một dòng gần đầu là O(n); 1M dòng là 1M phép ghi |
| Cây Fenwick | Sửa O(log n) nhưng splice là O(n), mà list có key thì chèn/xoá liên tục |
| `SumTree` copy-on-write của Zed | Đúng thuật toán, nhưng `Arc` và clone không cần thiết vì cây chỉ ở UI thread; không có run nén; tổng f32 |
| f32/f64 cho chiều cao | Cộng số thực không kết hợp, kết quả phụ thuộc hình dạng cây; f32 mất chính xác ở 32M px |

### 4.2 Dữ liệu: `Collection<T>` và nhật ký thao tác

Không có signal cho từng item. Một collection là một signal duy nhất giữ snapshot bất biến, cộng nhật ký thay đổi.

```rust
pub struct Collection<T: 'static> { /* Signal<Snapshot<T>> + log */ }

#[derive(Clone)]
pub struct Snapshot<T> {
    version: u64,
    items: PVec<T>,          // vector bền vững (cây chunk có Arc), chia sẻ cấu trúc, Send + Sync
}

pub enum Op {
    Splice { at: u64, removed: u64, inserted: u64 },
    Update { range: Range<u64> },   // nội dung đổi, key giữ nguyên
    Move   { from: Range<u64>, to: u64 },
    Reset,                          // đổi toàn bộ; người nhận diff theo key trên cửa sổ
}

impl<T> Collection<T> {
    pub fn snapshot(&self) -> Snapshot<T>;                         // O(1), Arc clone
    pub fn edit(&self, f: impl FnOnce(&mut Editor<T>));            // ghi log, version+1, một lần notify
    pub fn changes_since(&self, v: u64) -> Changes<'_>;            // Ops hoặc Reset nếu log đã cắt
}

pub trait Keyed { type Key: Hash + Eq + Clone + Send + Sync + 'static; fn key(&self) -> Self::Key; }
```

- `PVec<T>`: vector bền vững kiểu RRB/chunk tree (mỗi chunk `Arc<[T]>`). Snapshot gửi được sang worker mà không copy;
  sửa một item copy một chunk và đường lên gốc. Có thể dùng crate `imbl` (unsafe bên trong nhưng không có state toàn
  cục, nên hợp quy tắc của AGENTS.md) hoặc tự viết; đề xuất tự viết một cây chunk nhỏ để kiểm soát chunk size và
  summary.
- Nhật ký giữ có giới hạn (ví dụ 4.096 op hoặc theo byte). Người đọc chậm hơn thế thì nhận `Reset`.
- Người tiêu thụ (virtual list, view sort/filter, selection) mỗi frame đọc `changes_since(version đã thấy)`. Chi phí là
  O(số op), không phải O(n).
- `Reset` (ví dụ tải lại từ server): list tìm lại anchor theo key (mục 5.6), diff theo key **chỉ trên cửa sổ** đang
  materialize, xoá cây chiều cao về một run `Estimated` rồi đặt lại chiều cao đã biết theo key (mục 4.4).

### 4.3 View: sort và filter

```rust
pub struct View<T> {
    source: Snapshot<T>,
    perm: Option<Arc<[u32]>>,   // vị trí view → vị trí nguồn; None = đồng nhất
    inv:  Option<Arc<[u32]>>,   // vị trí nguồn → vị trí view (u32::MAX nếu bị lọc)
    source_version: u64,
}
```

- **Dựng lần đầu, hoặc đổi tiêu chí sort/filter**: chạy trên worker (rayon), đầu vào là snapshot. 1M item sort song
  song khoảng vài chục ms. Kết quả về UI thread qua `mailbox` cùng `source_version`. Trong lúc chờ, list giữ view cũ
  (nhất quán, chỉ cũ) và một signal trạng thái `Pending` để UI hiện chỉ báo. Yêu cầu mới huỷ yêu cầu cũ (token huỷ).
- **Nguồn đổi trong lúc worker chạy**: khi kết quả về, op từ `source_version` tới hiện tại được áp lên kết quả. Ít op
  thì áp tăng dần; nhiều thì chạy lại.
- **Duy trì tăng dần** khi view đã có: với view có sort, `perm` được giữ trong một cây thứ tự (order-statistic B-tree)
  khoá `(sort key, vị trí nguồn)`. Chèn, xoá, sửa một item là O(log n), và sinh ra `Op` trên không gian view (ví dụ
  `Update` nguồn thành `Move` trong view nếu sort key đổi). Filter thêm/bớt item tương tự. Như vậy virtual list chỉ
  thấy một nguồn op duy nhất, dù dữ liệu thô hay đã qua view.
- **Ngưỡng**: một lô op nhỏ (ví dụ dưới vài nghìn) áp tăng dần trên UI thread trong frame; lô lớn hơn thì gửi sang
  worker như dựng lại.
- **Tree grid** (cây có mở/đóng) là một view làm phẳng: mỗi dòng có `level`; mở một node là `Splice` chèn con, đóng là
  `Splice` xoá. Cùng máy móc, không cần widget riêng.

### 4.4 Chiều cao theo key

Chiều cao gắn với item, không gắn với vị trí. Khi view đổi hoàn toàn (sort mới), cây chiều cao phải được dựng lại theo
thứ tự mới.

- Giữ thêm `measured_by_key: HashMap<Key, (Fixed, width_gen)>` cho các dòng đã đo (TanStack cũng cache theo key,
  `index.ts:269`). Số phần tử bằng số dòng đã từng đo, thường nhỏ hơn n rất nhiều; có thể giới hạn bằng LRU.
- Dựng lại cây cho view mới: một run `Estimated` cho cả list, rồi với mỗi key đã đo tìm vị trí mới qua `inv`, sắp xếp
  các vị trí, chèn. Chi phí O(m log m) với m là số dòng đã đo, không phải O(n). Phần này làm trên worker cùng lúc với
  sort.

### 4.5 Selection

```rust
pub struct Selection {
    mode: Mode,            // Include | Exclude ("chọn tất cả trừ ...")
    ranges: RangeSet,      // khoảng rời nhau trong không gian vị trí view, B-tree
    anchor: Option<Key>,   // điểm bắt đầu của shift-click
    active: Option<Key>,   // dòng đang focus (con trỏ bàn phím)
    version: Signal<u64>,
}
```

- `is_selected(i)`: O(log r) với r là số khoảng. Chọn tất cả: O(1) (`mode = Exclude`, `ranges` rỗng). Shift-click
  một khoảng 500k dòng: O(log r).
- `Op::Splice` dịch các khoảng phía sau và cắt khoảng bị xoá: O(log r + số khoảng bị chạm).
- View đổi thứ tự (sort mới): khoảng trong view cũ không còn liền nhau. Worker đang có cả `perm` cũ lẫn `perm` mới,
  nên nó dịch selection luôn: đi qua các vị trí được chọn trong view cũ, đổi sang vị trí view mới, gộp thành khoảng.
  Trường hợp xấu nhất là O(n) nhưng chạy trên worker, giao về cùng view mới, nên UI thấy view và selection mới cùng một
  frame.
- `active` và `anchor` là key, nên luôn tìm lại được qua `inv` trong O(1).
- API xuất ra: `selected_count()` O(log r) (tính từ summary của `RangeSet`), `selected_keys()` là iterator lười.
- Trong dòng: `let selected = computed(move || sel.contains(row.index.get()))`. Đổi selection làm mỗi dòng đang
  materialize chạy lại một lần tra O(log r); nhờ equality cutoff ở computed (bất biến 3 của AGENTS.md) chỉ dòng đổi
  trạng thái mới vẽ lại.

Đã cân nhắc lưu selection là tập key: chọn tất cả 1M dòng thành 1M phần tử, shift-click cũng vậy. Bỏ.

---

## 5. Virtual list trong cây node và layout

### 5.1 API

```rust
pub struct VirtualListProps<T: Keyed> {
    pub data: Shared<View<T>>,                    // so bằng con trỏ
    pub content_type: fn(&T) -> TypeIx,           // mặc định: một type
    pub extent: Extent,                           // Uniform(px) | Estimated(fn(&T) -> f32) | Measured
    pub overscan: Overscan,                       // mặc định: 1 viewport mỗi phía cho dữ liệu, 0,5 cho materialize
    pub follow: Follow,                           // None | Tail (chat, log)
    pub selection: Option<Selection>,
    pub row: Slot<RowCtx<T>>,                     // component của một dòng
}

pub struct RowCtx<T> {
    pub item: Computed<T>,      // item tại vị trí hiện tại; đổi khi Op::Update chạm dòng này
    pub index: Signal<u64>,     // đổi khi có splice phía trên
    pub key: T::Key,            // không đổi trong đời instance
}

pub struct ListHandle { /* Copy */ }
impl ListHandle {
    pub fn anchor(&self) -> ListAnchor;
    pub fn scroll_to(&self, target: ScrollTarget, align: Align);   // Index | Key | Offset(f64) | End
    pub fn scroll_by(&self, dy: f32);
    pub fn visible(&self) -> Range<u64>;                            // reactive
    pub fn scroll_offset(&self) -> f64;                              // suy ra từ anchor
}
```

Table là virtual list có thêm mô hình cột (mục 5.7) và dòng là một hàng ô.

### 5.2 Ghép với Taffy

Mục 5.5 của tài liệu nghiên cứu chọn tự implement trait của Taffy trên cây node giữ lại. Trong `compute_child_layout`
mình được tự chọn thuật toán cho từng node (Blitz làm vậy cho inline và table). Virtual list dùng điều đó:

- **Với cha**, virtual list là một lá Taffy có kích thước do cha quyết định, như một scroll container. Theo quy tắc
  Flutter (`object.dart:2870`) nó là ranh giới layout: kích thước của nó không phụ thuộc vào dòng. Kích thước nội tại
  trục chính (khi style là `auto`) là `min(total(), max-height)`, tính O(1) từ summary; dùng cho list nhỏ như
  command palette 5 mục. Không bao giờ hỏi các dòng.
- **Bên trong**, các dòng đã materialize **không phải con Taffy của list**. Mỗi dòng là gốc layout riêng: rộng chặt
  bằng chiều rộng nội dung list, cao `MaxContent` (hoặc chặt khi `Extent::Uniform`). Đó là ranh giới layout đúng
  nghĩa: đổi một ô chỉ layout lại dòng đó, không chạm anh em (benchmark mục 5.2: body 5.000 dòng chạy lại flexbox trên
  mọi dòng khi một dòng đổi chiều cao, 27,6 ms; ở đây là một dòng).
- Cache của dòng sống qua frame. Scroll không đổi ràng buộc của dòng, nên không layout lại dòng nào.
- Kết quả: cây Taffy chỉ thấy toạ độ cục bộ nhỏ. Không có node Taffy nào cho dòng chưa materialize.

### 5.3 Thuật toán mỗi frame

Ký hiệu: n là số dòng, w là số dòng trong cửa sổ materialize (cỡ 30–80), k là số dòng mới vào trong frame, o là số op
dữ liệu mới.

1. **Áp op dữ liệu** (`changes_since`): mỗi op cập nhật `ExtentTree`, anchor (mục 5.6), selection, và đánh dấu dòng
   materialize bị chạm. O(o log n).
2. **Áp input scroll** vào anchor: `offset += delta`; trong khi `offset >= height(index)` thì sang dòng kế, trong khi
   `offset < 0` thì lùi. Delta lớn hơn khoảng 4 viewport (kéo scrollbar, `Ctrl+End`, nhảy tới key) thì seek thẳng
   bằng `index_at` trong O(log n). Kẹp ở hai đầu.
3. **Tính cửa sổ**: đi xuôi từ anchor bằng cursor của `ExtentTree` cho tới khi phủ viewport + overscan sau, đi ngược
   tới overscan trước. Chiều cao dòng chưa đo dùng ước lượng. O(w + log n).
4. **Đối chiếu cửa sổ với tập materialize theo key**: dòng ra khỏi cửa sổ vào pool theo content type (trừ dòng bị
   ghim, mục 5.5). Dòng vào được chia hai loại:
   - **Bắt buộc**: giao với viewport. Dựng ngay trong frame, đồng bộ.
   - **Prefetch**: chỉ nằm trong overscan. Dựng nếu còn ngân sách (mục 6.2).
5. **Dựng dòng mới**: lấy cây node từ pool cùng type nếu có, chạy `setup` mới với key mới, render, reconcile vào cây
   node cũ (mục 6.1). Dòng bị `Op::Update` chạm thì chỉ cập nhật `item`, binding trực tiếp chạy lại.
6. **Layout các dòng mới hoặc bẩn** như gốc riêng. Ghi chiều cao đo được vào `ExtentTree` và `measured_by_key`, cập
   nhật trung bình trượt của content type.
7. **Sửa anchor sau khi đo**: dòng phía trên anchor đổi chiều cao không làm gì cả, vì anchor là `(index, offset)`.
   Chỉ khi chính dòng anchor đổi chiều cao thì giữ `offset` tuyệt đối (mặc định, như `PendingScroll::Absolute` của Zed)
   hoặc theo tỉ lệ (khi đổi chiều rộng, như `Proportional`, `list.rs:418-440`). Nếu cửa sổ không còn phủ viewport do
   ước lượng sai thì lặp lại bước 3–6, tối đa 2 vòng (Flutter dùng vòng `correctBy`, nhưng ở đây chỉ phần thiếu được
   dựng thêm).
8. **Đặt vị trí**: mỗi dòng có `y` f32 so với gốc cửa sổ. Gốc là đầu dòng `base`, một dòng còn trong cửa sổ; chỉ đổi
   base khi nó rời cửa sổ. Khi đổi base, vị trí mọi dòng dịch một hằng số: O(w) phép ghi property. Scroll transform của
   cửa sổ là `-(y_anchor + offset)`.
9. **Paint**: mỗi dòng là repaint boundary có chunk giữ lại (mục 6.7 điểm 5). Scroll trong cửa sổ đã có chỉ ghi một
   entry transform trong property tree; không layout, không ghi lại chunk.
10. **Accessibility**: chỉ gửi node đổi (mục 7).
11. **Scrollbar**: `thumb = offset_of(anchor.index) + anchor.offset` (f64) chia cho `total()`. Lúc kéo thumb thì đóng
    băng `total` tại thời điểm bắt đầu kéo (như Zed, `list.rs:847-853`) để thumb không trôi khỏi con trỏ khi ước lượng
    đổi.

Chi phí một frame: O(o log n + log n + w + k × chi phí một dòng). Không có thành phần nào tỉ lệ với n. Frame chỉ có
scroll trong cửa sổ đã materialize: O(1) cộng một lần ghi property.

### 5.4 Gốc cửa sổ và property tree

- Mục 6.7 điểm 1 đặt scroll offset vào bảng transform. Với virtual list, entry scroll là một f32 nhỏ (so với gốc
  cửa sổ), không phải offset tuyệt đối.
- Mục 6.7 điểm 15 muốn render thread tự chạy scroll và fling khi UI thread bận. Với virtual list, render thread chỉ
  scroll được trong phạm vi cửa sổ đã materialize: commit gửi kèm `[y_min, y_max]` đã có nội dung. Ra ngoài thì vẽ nền
  trống (như checkerboard của Chromium) cho tới khi UI thread materialize. Overscan cần đủ để phủ fling trong vài frame
  UI thread bận.

### 5.5 Dòng bị ghim

Các dòng sau luôn được materialize dù ở ngoài cửa sổ (Zed giữ dòng đang focus, `list.rs:1248-1265`; ARIA yêu cầu dòng
`activedescendant` tồn tại):

- dòng đang có focus bàn phím hoặc chứa focus (ví dụ đang sửa một ô);
- dòng `active` của selection;
- dòng mà trình đọc màn hình đang đứng (focus của AccessKit);
- dòng đang có IME composition;
- dòng sticky (header nhóm), được đặt ở mép viewport.

Dòng bị ghim nằm ngoài cửa sổ thì được layout và có node a11y, nhưng không paint (nằm ngoài clip).

### 5.6 Giữ anchor khi dữ liệu đổi

- `Splice` phía trên anchor: `index += inserted - removed`. Nội dung nhìn thấy đứng yên (Zed `list.rs:528-537`).
- `Splice` xoá chính dòng anchor: tìm dòng kế còn sống. Anchor giữ thêm key của vài dòng nhìn thấy tiếp theo làm dự
  phòng (giống Chromium chọn anchor khác khi anchor cũ biến mất).
- `Move`, `Reset`, view mới: tìm lại `index` qua key (`inv`, O(1)). Không giới hạn cửa sổ tìm như Compose
  (`LazyLayoutNearestRangeState`), vì `inv` là mảng đầy đủ.
- Ở đầu list (index 0, offset 0) và đang chèn ở đầu: mặc định giữ nội dung đứng yên. Chromium tắt anchoring khi offset
  bằng 0 (spec §2.2.2); với feed mới nhất ở trên thì người dùng chọn `Follow::Head`.
- `Follow::Tail` (chat, log): anchor là cuối list; dòng mới thêm vào thì vẫn ở cuối. Người dùng scroll lên thì thôi
  follow, scroll về đáy thì follow lại (Zed `FollowState`, `list.rs:98-145`). `message_scroller.rs` của shadcn chuyển
  sang cơ chế này.
- Dòng đang nhìn thấy đổi chiều cao vì nội dung (stream text): giữ `offset` của anchor. Dòng phía trên anchor đổi
  không ảnh hưởng (quy tắc của TanStack, `index.ts:2031-2098`, có sẵn nhờ cách biểu diễn anchor).

### 5.7 Table: cột

- Shadcn `table.rs` hôm nay mỗi dòng là một grid với track do người gọi đặt; track `Auto` không khớp giữa các dòng
  (ghi chú đầu `crates/shadcn/src/table.rs`). Với 1M dòng không thể đo `Auto` trên mọi dòng.
- Mô hình cột riêng, ngoài Taffy: `Column { width: Px | Fr | Auto, min, max, resizable, sticky }`. Chiều rộng cột tính
  một lần cho cả table rồi đưa vào mỗi dòng làm track cố định, nên mọi dòng thẳng cột và mỗi dòng có ràng buộc chặt.
- `Auto` đo trên header cộng các dòng đã materialize, và **chỉ tăng** (không co khi scroll) cho tới khi người dùng
  reset hoặc dữ liệu `Reset`. Chọn vậy để cột không rung khi scroll. Glide Data Grid và AG Grid cũng không đo toàn bộ
  dữ liệu (chưa kiểm chứng trong nguồn).
- Đổi chiều rộng cột là đổi chiều rộng nội dung dòng: tăng `width_generation`, đo lại dòng đang materialize, anchor
  giữ theo tỉ lệ.
- Nhiều cột (hàng trăm): trục ngang dùng lại chính `ExtentTree` cho cột, cửa sổ hai chiều. Ô là đơn vị materialize
  thay cho dòng; cột sticky bị ghim.

### 5.8 Nội dung dài nhưng không phải list

Trang docs dài, form dài, nội dung không đồng nhất: không đáng dùng virtual list. Thêm style `content_visibility(auto)`
như Chromium: cây con ngoài viewport (margin 150%) bỏ qua layout và paint, dùng kích thước đo lần cuối. Node vẫn tồn
tại, nên focus, tab order và accessibility vẫn đầy đủ. Đây là công cụ cho n cỡ hàng nghìn; virtual list cho n cỡ triệu.

---

## 6. Dựng dòng, tái dùng, prefetch và text

### 6.1 Tái dùng dòng

- Pool theo content type. Mặc định giữ `max(7, số dòng trong một viewport)` mỗi type: 7 là con số của Compose/
  RecyclerView (`lazy/layout/LazyLayout.kt:170-175`); thêm một viewport để kéo scrollbar xa không phải tạo node mới.
- Dòng vào cửa sổ lấy một mục từ pool: giữ cây node giữ lại, slot paint chunk và vùng instance buffer; **huỷ scope cũ
  và chạy `setup` mới** với key mới (giống Compose quên `remember` khi tái dùng). Render mới reconcile vào cây node
  cũ: node cùng kiểu được vá, không cấp phát.
- Không có chế độ "rebind" giữ nguyên `setup` và chỉ đổi item. Nó nhanh hơn một chút nhưng làm state cục bộ của dòng
  (mở rộng, đang sửa) dính sang item khác. State cần sống qua scroll thì lưu ngoài, theo key.
- Dòng bị `Op::Update` chạm mà vẫn trong cửa sổ: không tái tạo, chỉ đổi `item`; binding trực tiếp (mục 4.5) cập nhật
  thẳng thuộc tính của node.

### 6.2 Ngân sách và prefetch

- Ngân sách frame ở 120 Hz là 8,33 ms. Thời hạn tính từ thời điểm present dự kiến (mục 6.7 điểm 14), không phải
  `Instant::now()` đầu frame.
- Trung bình trượt theo content type cho từng bước (setup + render, layout, paint), công thức `cũ*3/4 + mới/4` như
  Compose (`LazyLayoutPrefetchState.kt:401-411`). Dòng prefetch chỉ được dựng khi `thời gian còn lại > trung bình`.
  Dòng bắt buộc luôn được dựng.
- Đơn vị không chia nhỏ là một dòng. Mục 4.6 của tài liệu nghiên cứu nói "như PausableComposition"; nhưng mình không
  dừng được một closure Rust giữa chừng, và một dòng shadcn đủ nhỏ. Chỉ khi một dòng lớn hơn ngân sách (dòng chứa
  chart) thì tách thành dòng con hoặc dùng `content_visibility` bên trong.
- Hướng prefetch theo vận tốc scroll: overscan phía trước theo hướng scroll lớn hơn phía sau.
- Rảnh (không có input, không animation): prefetch thêm tới hết cache window, và đo trước chiều cao các dòng gần đó để
  ước lượng chính xác hơn.

### 6.3 Text shaping khi scroll nhanh

Ước lượng, 32 px mỗi dòng, 5 ô text mỗi dòng, một lần shape ô 20–50 µs (chưa đo với Parley, phải bench):

| Tình huống | Dòng mới mỗi frame | Shape mỗi frame | Thời gian |
| --- | --- | --- | --- |
| Lăn chuột | 1–3 | 5–15 | dưới 1 ms |
| Fling 20.000 px/s ở 120 Hz | khoảng 5 | khoảng 25 | khoảng 1 ms |
| Kéo scrollbar qua 1M dòng | cả viewport (30) | 150 | 3–7,5 ms, vượt ngân sách khi cộng layout và paint |

Thiết kế:

1. **Cache shaping theo nội dung, tách khỏi ngắt dòng** (mục 7.2 và 7.4 của tài liệu). Scroll ngược lại vùng vừa xem
   không shape lại.
2. **Cache giữ những gì list còn cần, không chỉ hai frame.** ADR-0008 cho cache giữ những gì hai frame cuối đã vẽ.
   Với list, entry của dòng trong pool và cache window cũng được tính là "đang dùng"; nếu không, scroll qua lại sẽ
   shape lại liên tục.
3. **Shape song song trên worker.** Shaping là hàm thuần (văn bản, font, style → layout). Khi số ô mới trong frame
   vượt ngưỡng, các yêu cầu shape được chia cho pool worker, mỗi worker có `FontContext`/`LayoutContext` riêng của
   Parley, và frame chờ kết quả (join đồng bộ, không trễ frame). Prefetch thì shape trước trên worker cho các dòng sắp
   vào theo vận tốc, không cần join.
4. **Raster glyph** dùng atlas nhiều trang (mục 6.7 điểm 10). Glyph mới khi kéo scrollbar qua dữ liệu lạ có thể nhiều;
   raster cũng chạy song song được.
5. **Không dùng placeholder.** Dòng bắt buộc luôn được vẽ đầy đủ; nếu frame vượt ngân sách khi kéo scrollbar thì chấp
   nhận trễ một frame thay vì vẽ khung xương. Placeholder chỉ dùng khi dữ liệu chưa có (nguồn từ xa, mục 9).

---

## 7. Bàn phím và accessibility

### 7.1 Bàn phím

- Lên/xuống: `active` ±1 theo view, cuộn tối thiểu để dòng nằm trong viewport. Home/End, `Ctrl+Home`/`Ctrl+End`:
  O(log n). PageUp/PageDown: `index_at(offset(active) ± chiều cao viewport)`, không phải bước cố định như Masonry
  (2000 px, `virtual_scroll.rs:574`).
- Shift + phím: mở rộng khoảng từ `selection.anchor`. `Ctrl+A`: chọn tất cả O(1).
- Typeahead (gõ chữ để nhảy): tìm trên dữ liệu (view), không phải trên node; chạy trên worker nếu n lớn.
- Focus: một tab stop cho cả list (roving). Focus bàn phím nằm trên node của dòng `active`, dòng này luôn bị ghim.

### 7.2 Accessibility

- Container: `Role::ListBox`/`List` cho list, `Grid`/`TreeGrid` cho table có tương tác, `Table` cho table chỉ đọc.
  Đặt `size_of_set = n` (đi tới UIA và AT-SPI hôm nay), `row_count = n` và `column_count`.
  `scroll_y`, `scroll_y_min/max` là f64 tính từ anchor và `total()`, nhất quán với scrollbar.
- Mỗi dòng đã materialize: `position_in_set` và `row_index` (đánh số từ 0 theo AccessKit; adapter đổi sang 1-based
  khi xuất ra ARIA/UIA). Ô có `column_index`.
- Cây chứa: cửa sổ materialize cộng dòng bị ghim. Dòng trong overscan nhưng ngoài viewport được đánh dấu ẩn khỏi
  màn hình nhưng vẫn có trong cây (như `hidden` trong dải cache của Flutter), để trình đọc màn hình đọc liền sang dòng
  kế mà không phải chờ scroll.
- Action: `ScrollUp/Down` (theo `Item` hoặc `Page`), `SetScrollOffset` (đổi f64 → anchor qua `index_at`),
  `ScrollIntoView` trên dòng, `Focus` trên dòng. Khi trình đọc màn hình đi tới dòng cuối của cửa sổ, list dời cửa sổ
  theo, giống người dùng scroll.
- Update chỉ chứa node đổi (mục 7.5). Cửa sổ dời thì gửi lại container (danh sách con đổi) cộng dòng mới; dòng tái
  dùng giữ `NodeId` theo key, không theo slot pool.
- **Thiếu ở thượng nguồn**: không adapter nào đọc `row_count`/`row_index`; Windows thiếu Grid/Table/Scroll provider và
  `VirtualizedItemPattern`; macOS thiếu `accessibilityRowCount`; AT-SPI thiếu interface `Table`. Theo quy tắc "không
  loại phương án vì công sức", mình đóng góp các phần này cho AccessKit: Grid/Table/TableItem/Scroll provider và
  `ItemContainerPattern` + `VirtualizedItemPattern` cho UIA (để Narrator yêu cầu app materialize dòng ngoài cửa sổ),
  `accessibilityRowCount`/`accessibilityIndex` cho macOS, `Table`/`TableCell` cho AT-SPI. Cần một action mới kiểu
  "realize item tại index" trong AccessKit.
- Find-in-page (`Ctrl+F` trong app): tìm trên dữ liệu, rồi `scroll_to(Key)`. Không bao giờ dựa vào node đã
  materialize.

---

## 8. Bất biến và kiểm thử

### 8.1 Bất biến

1. **Anchor hợp lệ**: `n == 0` hoặc `index < n` và `0 <= offset < height(index)`.
2. **Không nhảy**: mọi thay đổi chiều cao hoặc splice hoàn toàn nằm phía trên anchor không đổi vị trí trên màn hình
   của bất kỳ dòng nào đang nhìn thấy.
3. **Summary đúng**: mọi truy vấn của `ExtentTree` bằng kết quả tính trên mảng `Vec<Option<Fixed>>` (oracle), tuyệt
   đối, không dung sai (nhờ số nguyên).
4. **Cửa sổ đúng**: tập materialize chứa mọi dòng giao viewport, mọi dòng bị ghim; key của mỗi dòng materialize bằng
   key của view tại index của nó.
5. **Tăng dần bằng dựng lạnh**: sau mọi bước, (key, y trên màn hình) của các dòng nhìn thấy bằng kết quả dựng lạnh từ
   (dữ liệu, `measured_by_key`, key và offset của anchor). Đây là bất biến "incremental = cold" của AGENTS.md cho list.
6. **f32 nhỏ**: mọi toạ độ f32 trong cây con của list có trị tuyệt đối dưới 2^20.
7. **Chi phí không phụ thuộc n**: số node, số lần layout, số lần cấp phát mỗi frame của cùng một kịch bản là như nhau
   với n = 10^3, 10^6, 10^8.
8. **Selection đúng**: `is_selected` bằng oracle là tập key, qua mọi chuỗi op, sort, filter.
9. **Accessibility**: `position_in_set` đúng; dòng focus luôn có trong cây; `scroll_y` đơn điệu theo anchor.

### 8.2 Test

- **Property test có seed** cho `ExtentTree` so với oracle `Vec`: `set_height`, `splice`, `index_at`, `offset_of`,
  đổi ước lượng, đổi `width_generation`. Chạy cả với run `Uniform` và `Dense`.
- **Property test có seed** cho list: chuỗi ngẫu nhiên gồm scroll, kéo scrollbar, splice ở trên/trong/dưới cửa sổ,
  update đổi chiều cao, sort, filter, resize. Sau mỗi bước kiểm bất biến 1–6 và so với dựng lạnh.
- **Selection** so với oracle tập key, cùng chuỗi op.
- **Scenario stress** (ADR-0010): table 1M dòng × 8 cột, dòng cao khác nhau. Lăn chuột, fling, kéo scrollbar từ đầu
  tới cuối, `Ctrl+End`, sort theo cột, filter, chèn 1.000 dòng phía trên anchor, stream text vào dòng nhìn thấy.
  Ghi thời gian frame p50/p99 và số dòng dựng mỗi frame.
- **Ngân sách cấp phát** (mục 8 tài liệu, đếm theo thread): scroll trong cửa sổ đã có là 0 cấp phát; scroll có dòng
  mới là tối đa C × k.
- **Bất biến 7**: cùng scenario với n = 10^3, 10^6, 10^8 phải cho cùng số node, số lần layout, số cấp phát.
- **Accessibility snapshot**: cây AccessKit sau mỗi bước của scenario, kiểm `size_of_set`, `position_in_set`, dòng
  focus.
- **Bench**: `ExtentTree` 10^8 dòng (seek, set, splice), dựng view 1M dòng trên worker, shape một viewport ô mới.

---

## 9. Dữ liệu từ xa và dữ liệu không đủ

- `Collection` có thể chỉ biết `len` (hoặc không biết, như Flutter `childCount` null, `widgets/sliver.dart:1181-1215`)
  mà chưa có item. Item là `Loaded(T)` hoặc `Pending`. List vẫn layout dòng `Pending` với chiều cao ước lượng và vẽ
  placeholder; khoảng index cần tải được báo ra qua một signal `wanted: Range<u64>` (giống action `Fetch` của Masonry,
  `virtual_scroll.rs:57-88`), app tải và đưa vào qua `mailbox` dưới dạng `Op::Update`.
- `len` chưa biết: `row_count` không đặt (AccessKit không có giá trị "−1"), scrollbar dùng ước lượng tăng dần.

---

## 10. Xung đột với kế hoạch hiện tại

| Chỗ trong kế hoạch | Xung đột | Cách giải |
| --- | --- | --- |
| Mục 4.5: collection đăng ký trong `setup` (`items.register`) | List lớn không thể có một component cho mỗi item để đăng ký | List lấy dữ liệu từ `Collection`/`View`, không qua đăng ký. `register` vẫn dùng cho menu, select nhỏ. Command, Select, Combobox có nhiều mục thì dựng trên virtual list |
| Mục 4.6: "prefetch như PausableComposition" | Không dừng được giữa một closure Rust | Đơn vị là một dòng; ngân sách theo trung bình trượt; dòng quá lớn thì tách |
| Mục 4.4: danh tính = vị trí + key + kiểu | Dòng tái dùng từ pool đổi key | Key của dòng là key item; pool chỉ giữ node và tài nguyên paint, không giữ instance. Danh tính instance vẫn đúng quy tắc |
| Mục 5.5: cây Taffy giữ lại, mọi node là node Taffy | Dòng của list không phải con Taffy của list | Virtual list có thuật toán layout riêng trong `compute_child_layout`; mỗi dòng là gốc layout riêng |
| Mục 5.2 và `shadcn/src/table.rs`: dòng là grid, cột `Auto` | Không thể đo `Auto` trên 1M dòng | Mô hình cột riêng; `Auto` đo trên dòng đã thấy và chỉ tăng |
| Mục 6.7 điểm 1: scroll offset là một entry transform | Offset tuyệt đối f32 sai ở 32M px | Entry chỉ giữ offset cục bộ so với gốc cửa sổ; vị trí thật là anchor |
| Mục 6.7 điểm 15: render thread tự scroll và fling | Render thread không materialize được dòng | Commit gửi kèm phạm vi đã có nội dung; ngoài phạm vi thì nền trống tới khi UI thread kịp |
| ADR-0008: cache giữ những gì hai frame cuối đã vẽ | Scroll qua lại làm shape lại | Dòng trong pool và cache window tính là đang dùng |
| Mục 7.5: AccessKit chỉ gửi node đổi | Cửa sổ dời mỗi frame khi scroll nhanh | Vẫn đúng hợp đồng; container gửi lại khi con đổi. Đo chi phí update khi fling |
| `message_scroller.rs` tự giữ anchor và spacer | Trùng chức năng | Viết lại trên virtual list với `Follow::Tail` |

---

## 11. Rủi ro còn mở

1. **Scrollbar nhảy khi ước lượng sai nhiều.** Dòng cao rất khác nhau (chat có ảnh) làm `total()` đổi khi đo thêm.
   Thumb đổi kích thước và vị trí dù nội dung đứng yên. Giảm bằng ước lượng theo content type, `Extent::Estimated` từ
   dữ liệu (số dòng text), đo trước khi rảnh, đóng băng lúc kéo. Không loại bỏ được hoàn toàn; mọi hệ thống tham chiếu
   đều có hiện tượng này.
2. **Trình đọc màn hình chỉ thấy cửa sổ.** VoiceOver "đọc tất cả" và điều hướng theo bảng cần đóng góp thượng nguồn
   cho AccessKit (mục 7.2). Phải thử với NVDA, Narrator, VoiceOver, Orca.
3. **Kéo scrollbar qua dữ liệu chưa từng thấy** có thể vượt 8,33 ms (shape + raster glyph cho cả viewport). Shaping
   song song phải được bench thật với Parley.
4. **Chi phí `PVec` và cây thứ tự** cho view có sort: bộ nhớ (1M item × (perm + inv) = 8 MB) và thời gian cập nhật
   tăng dần. Cần bench với 10^7.
5. **Chiều cao dòng phụ thuộc chiều rộng cột**: kéo đổi cột là đo lại mọi dòng materialize mỗi frame trong lúc kéo.
   Có thể cần giữ chiều cao cũ trong lúc kéo và đo lại khi thả.
6. **Chọn văn bản kéo qua nhiều dòng** (copy một khoảng) chạm dòng chưa materialize: selection văn bản phải được định
   nghĩa trên dữ liệu, không trên node.
7. **Dòng sticky và nhóm có header** chưa có thiết kế chi tiết (dòng bị ghim ở mép là hướng đi).
8. **List lồng list** (mỗi dòng có list ngang, như kho ảnh): mỗi list con cần anchor riêng và ngân sách chia sẻ.
9. **`imbl` hay tự viết `PVec`**: chưa quyết; `imbl` có `unsafe` bên trong, hợp quy tắc vì không có state toàn cục,
   nhưng phải đọc kỹ.
10. **Đóng góp AccessKit** phụ thuộc người duy trì thượng nguồn chấp nhận; trong lúc chờ có thể cần fork.
