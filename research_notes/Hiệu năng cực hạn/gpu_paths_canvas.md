# Path vector trên GPU, chữ đường cong và canvas vô hạn

Phạm vi: thiết kế đích cho `crates/gui` để (1) fill và stroke path tuỳ ý hoàn toàn trên GPU, thay tiny-skia; (2) vẽ
chữ bằng đường cong trên GPU (Slug) cho chữ phóng to hoặc đang animate; (3) canvas vô hạn có zoom. Đọc kèm
`AGENTS.md`, `docs/research-2026-11-21.md` mục 6 và 7. Mọi đường dẫn là tương đối với gốc repo.

Mã tham chiếu đã đọc: `references/vello` (sparse strips, compute research, glifo), `references/zed` (GPUI wgpu),
`references/makepad` (Slug, feather), `references/skia` (Graphite, clone sparse), `references/slug` (shader tham
chiếu của Lengyel), `references/harfbuzz` (hb-gpu), `references/pathfinder`, `references/forma`.

---

## 0. Kết luận ngắn

1. **Path:** tự viết một rasterizer "coverage diện tích chính xác theo tile", chia hai nửa:
   - compute shader làm phần phụ thuộc phép biến đổi: flatten (kể cả mở rộng stroke) thành đoạn thẳng trong toạ độ
     thiết bị, chia vào tile 16×16, tính backdrop (winding đầu tile);
   - fragment shader của render pass chính tính coverage diện tích chính xác của từng pixel từ các đoạn trong tile
     (công thức của `fill_path` trong vello, `references/vello/research/vello_shaders/shader/fine.wgsl:1011-1061`),
     áp fill rule, nhân paint và clip.
   - Không atlas mask, không MSAA, không đọc ngược về CPU, không tràn buffer (CPU biết cận trên số đoạn và số tile
     trước khi dispatch).
2. **Chữ:** atlas bitmap giữ cho chữ UI tĩnh, thẳng trục, ≤ 128 ppem. Chữ trong canvas zoom, chữ bị xoay/nghiêng,
   chữ đang animate scale và chữ > 128 ppem dùng **Slug** trên storage buffer (port từ shader WGSL của hb-gpu, dữ liệu
   band chuẩn bị một lần mỗi glyph, không phụ thuộc cỡ chữ).
3. **Canvas:** camera là một node của transform tree, giữ `f64`. GPU chỉ nhận toạ độ tương đối với camera theo từng
   "ô neo" (relative-to-center), nên pan chỉ ghi vài entry. Culling bằng cây AABB động. Hai chế độ vẽ tự chọn theo
   chi phí: **vẽ thẳng** (mọi frame raster lại path đang thấy, nét ngay cả khi đang zoom) và **tile cache** kiểu
   Chromium/bản đồ (quadtree tile theo mức zoom, tile thô thay khi thiếu) cho cảnh quá lớn.

---

## 1. Hiện trạng trong repo

- `Item::Shapes` (`crates/gui/src/scene.rs`) chứa `Vec<Shape>`; `Shape` (`crates/gui/src/shape.rs`) chỉ có
  `MoveTo/LineTo/QuadTo/CubicTo/Close`, một màu fill, một stroke `(màu, độ rộng)`. Không có fill rule, không gradient
  cho path, không join/cap/dash tuỳ chọn.
- Path được raster trên CPU bằng tiny-skia (`crates/gui/src/gpu/raster.rs:10-38`, luôn `FillRule::Winding`, cap và
  join tròn), cache theo hash (`gpu/mod.rs:1498-1560`, `shape_raster_key`) rồi upload thành texture riêng.
- Icon Lucide đi qua resvg + tiny-skia (`crates/gui/src/icon.rs:177`) vào atlas.
- `Renderer::capture` trả `tiny_skia::Pixmap` (`scene.rs`), tức tiny-skia còn là kiểu dữ liệu ảnh chụp.
- Thiết bị xin `Limits::downlevel_defaults()` (`gpu/mod.rs:267`): chỉ 4 storage buffer mỗi stage, không đủ cho compute
  path.
- Người dùng path hiện tại: `crates/shadcn/src/chart.rs`, `tooltip.rs`.
- Kế hoạch mục 6.7 điểm 11 giữ "fill và path phức tạp vẫn raster CPU, cache theo hash"; điểm 10 nói glyph quá
  ~128 ppem thì không cache bitmap; mục 7.3 nhắc Slug như một phương án. Ghi chú này thay các điểm đó.

---

## 2. So sánh các cách vẽ path trên GPU

### 2.1 Các họ kỹ thuật

| Kỹ thuật | Ai dùng | Cách tính coverage | Chất lượng AA | Chi phí khi zoom/biến đổi | Ghi chú |
| --- | --- | --- | --- | --- | --- |
| Compute toàn cảnh, coverage diện tích (prefix sum, bin, coarse, fine) | vello research; Skia Graphite `kComputeAnalyticAA` | Diện tích chính xác trên đoạn thẳng đã flatten, tile 16×16 (`research/vello_shaders/shader/shared/config.wgsl:46-47`) | Tốt nhất (box filter chính xác), có MSAA8/16 tuỳ chọn (`fine.wgsl:6-7`) | Làm lại mọi thứ trên GPU mỗi frame | ~20 dispatch (`research/vello_research/src/render.rs`, theo research mục 6.4), buffer bump cố định, tràn thì hỏng frame; vẫn ở `research/` |
| Sparse strips | vello_cpu, vello_gpu; Skia Graphite `kCPUSparseStripsMSAA8` | CPU flatten, chia tile 4×4 (`vello_common/src/tile.rs:263-266`), CPU tính alpha (`strip.rs:584-595`), GPU chỉ composite strip (`vello_gpu_shaders/shaders/render.wesl:396-401`) | Diện tích chính xác (vello); MSAA8 (Skia) | CPU làm lại flatten + coverage mỗi lần đổi scale | GPU không tính coverage, nên không phải "path trên GPU" thật; `vello_gpu` panic với mask layer (`vello_gpu/src/lib.rs:70-75`) |
| Bin trên CPU + winding từng pixel trên đường cong (kiểu Slug cho path) | GPUI 2026 (`zed/crates/gpui/src/path_winding.rs:1-26`, `gpui_wgpu/src/shaders.wgsl:1134-1310`) | Fragment cast tia trái và lên, cộng winding phân số trong nửa pixel, trộn hai tia theo trọng số Slug | Xấp xỉ tốt; không phải diện tích chính xác (góc nhọn, nét mảnh hơn 1 px lệch) | CPU bin lại mỗi khi scale đổi (cell ≥ 16 px, `path_winding.rs:135-150`) | Không cần compute; ô trong lấp đặc gộp thành tile lớn |
| Stencil-then-cover + MSAA | Skia Graphite `kTessellation` (wedge/curve/middle-out fan), Flutter Impeller, NV_path_rendering | Đếm winding vào stencil, phủ lại bằng bounds | MSAA 4× = 5 mức xám; kém hơn coverage phân tích với chữ và nét mảnh | Tessellate lại trên GPU (rẻ) | Skia vì vậy đẩy path nhỏ vào atlas raster CPU (`Device.cpp:2279-2287`, `kTessellationAndSmallAtlas`) |
| Loop–Blinn | (2005), ít ai dùng làm chính | Tam giác hoá + đánh giá đường cong ẩn trong fragment | Khoảng cách xấp xỉ bằng gradient (ddx/ddy), đổi ra opacity trong ±½ px (độ rộng "xác định theo kinh nghiệm"); hỏng gần cạnh tam giác, phải nhờ MSAA phần cứng (GPU Gems 3 ch. 25) | Tam giác hoá trên CPU | Lỗi với path tự cắt; đã bị các kỹ thuật trên vượt |
| Tessellation (lyon) + AA fringe/feather | iced (lyon + MSAA), Makepad (`draw/src/vector/triangulate.rs`, feather `draw/src/vector/feather.rs`) | Tam giác đặc + viền mờ, hoặc khoảng cách có dấu trong band (Makepad feather) | Phụ thuộc fringe; dễ sai ở nét mảnh, góc nhọn, path tự cắt | Tessellate lại khi tolerance không còn đủ | Makepad dùng cho bản đồ, nơi hình học tĩnh và nhiều |
| Coverage mask atlas | Skia Graphite `CoverageMaskRenderStep` + RasterPathAtlas/ComputePathAtlas; Chromium | Raster mask (CPU hoặc compute) rồi vẽ quad lấy mẫu | Bằng rasterizer bên dưới | Raster lại khi scale đổi | Tốn bộ nhớ, cần quản lý atlas, cấp phát mỗi frame khi zoom |
| Pathfinder (D3D9/D3D11) | Servo (cũ) | Tile 16×16 (`pathfinder/renderer/src/tiles.rs:19-20`), "fill" từng đoạn cộng diện tích vào mask tile, tile đặc vẽ thẳng có loại bỏ che khuất | Diện tích chính xác | GPU (D3D11 compute) hoặc CPU bin | Ý tưởng đúng; dự án ngừng phát triển |
| forma | Google (lưu trữ) | "Pixel segment" 64-bit gói toạ độ ô, diện tích kép và cover (`forma/forma/src/gpu/rasterizer/rasterizer.wgsl`), sort rồi tích luỹ | Diện tích chính xác | Toàn bộ trên GPU, sort mỗi frame | Sort toàn cảnh mỗi frame đắt; không giữ gì qua frame |

### 2.2 Chất lượng: tham chiếu là gì

- Skia CPU (và Chrome khi raster phần mềm) dùng analytic AA: coverage là diện tích, cùng họ với FreeType "smooth"
  và công thức của vello. Đây là chuẩn mắt người đã quen.
- MSAA 4×/8× cho 5/9 mức xám. Với nét 1 px và chữ, khác biệt thấy được. Skia Graphite thừa nhận điều này: path nhỏ
  được raster CPU vào atlas "for higher quality" (`references/skia/src/gpu/graphite/Device.cpp:2279-2287`).
- Coverage kiểu Slug (hai tia, trọng số theo khoảng cách cắt gần nhất, `references/slug/SlugPixelShader.hlsl:96-135`)
  đúng tuyệt đối với cạnh song song trục, xấp xỉ với cạnh chéo, góc nhọn và chi tiết mảnh hơn pixel. Nó đủ tốt cho
  chữ lớn, không phải lựa chọn tốt nhất cho path nhỏ hay hairline.
- Diện tích chính xác vẫn có "conflation artifact": hai hình chung một cạnh để lộ vệt mờ. Chrome cũng có vệt này, nên
  không phải lỗi so với tham chiếu. Ghi lại như một chỗ có thể vượt Chrome sau này (MSAA16 theo tile chỉ cho tile có
  nhiều path chung cạnh), không làm mặc định.

### 2.3 Đánh giá theo tiêu chí của mình

- **Giữ lại qua frame và damage:** kiến trúc của mình giữ paint chunk theo node, vẽ lại theo vùng hỏng (mục 6.7). Cách
  "compute toàn cảnh" của vello làm ngược lại: dựng lại cả cảnh trên GPU mỗi frame, có thứ tự vẽ riêng (ptcl) tách khỏi
  mọi primitive khác. Ghép nó vào uber-pipeline đồng nghĩa có hai renderer song song tranh thứ tự vẽ.
- **Thứ tự vẽ:** path phải xen giữa rect, chữ, ảnh theo đúng thứ tự paint. Cách nào cho ra "instance vẽ trong render
  pass chính" thì giữ được thứ tự tự nhiên; cách "raster cả cảnh vào texture" thì không.
- **Zoom liên tục (canvas):** phần phụ thuộc scale phải chạy trên GPU, nếu không CPU bin lại mọi path mỗi frame zoom.
  GPUI bin trên CPU là đủ cho editor, không đủ cho canvas có hàng chục nghìn path.
- **Chất lượng:** diện tích chính xác ≥ Skia CPU ≥ Slug ≥ MSAA.
- **Không lỗi khi cảnh lớn:** buffer bump cố định của vello là một lỗi thiết kế với mình. CPU của mình biết từng path
  và transform của nó, nên tính được cận trên trước khi dispatch.

**Chọn:** lấy thuật toán coverage diện tích của vello/Pathfinder, phần bin chạy compute như vello, nhưng đầu ra là
**instance tile vẽ trong render pass chính** như GPUI, với coverage tính ngay trong fragment shader. Đây là cách duy
nhất trong bảng đạt đồng thời: chất lượng cao nhất, thứ tự vẽ tự nhiên, zoom không tốn CPU, giữ được qua frame.

Lấy gì từ đâu:
- vello research: công thức diện tích (`fine.wgsl:1011-1061`), cách tính backdrop (`backdrop.wgsl`), cách đếm và cấp
  phát tile cho path (`path_count.wgsl`, `path_tiling.wgsl`). Thư mục shader có `UNLICENSE`
  (`research/vello_shaders/shader/UNLICENSE`, SPDX `Apache-2.0 OR MIT OR Unlicense`), chép tự do được.
- GPUI: mô hình "tile có danh sách đoạn + backdrop, tile trùng nội dung gộp thành hình chữ nhật, tile trong đặc vẽ một
  màu" (`path_winding.rs:1-26`, `:309`); fragment thoát sớm khi đã qua mọi đoạn (`shaders.wgsl:1276-1278`).
- Levien & Uguray: mở rộng stroke trên GPU (xem 3.4).
- Skia: cây quyết định "hình đơn giản thì renderer phân tích riêng" (`Device.cpp:2212-2258`: rect căn pixel không AA,
  rrect phân tích, cung tròn riêng) — mình đã có SDF quad cho rect, rrect, bóng; thêm capsule và cung tròn.

---

## 3. Thiết kế đích: path renderer

### 3.1 Mô hình dữ liệu (CPU)

```text
PathData (bất biến, chia sẻ bằng Arc, khoá theo PathId + version)
  verbs, points: Vec<[f32;2]> trong toạ độ cục bộ của node
  bounds cục bộ
  mỗi curve: hằng số Wang (max |P0 - 2P1 + P2|, với cubic là max của hai sai phân bậc hai)
  fill_rule: NonZero | EvenOdd

PathStyle
  Fill(paint) | Stroke { width, join, miter_limit, cap, dash: Option<Dash>, paint }
  paint: Solid | Linear | Radial | Conic(sweep) | Image(pattern)   (cùng bảng gradient đang có)

Item::Path { path: Arc<PathData>, style: PathStyle, clip_id, transform_id }   // thay Item::Shapes
```

- `Shape` hiện tại được thay bằng `PathData` + `PathStyle` (không giữ tương thích; sửa `chart.rs`, `tooltip.rs`).
- Hình mà shader đã có công thức đóng **không** đi qua path: rect, rrect, viền, bóng, và thêm mới: ellipse, capsule
  (đoạn thẳng có đầu tròn), cung tròn. Builder của `PathData` nhận diện các hình này (như Skia `is_simple_shape`) và
  phát SDF quad thay vì path.
- Icon Lucide: SVG được parse một lần thành `PathData` + stroke (bỏ resvg/tiny-skia khỏi đường vẽ).

### 3.2 Dữ liệu trên GPU

| Buffer | Nội dung | Vòng đời |
| --- | --- | --- |
| `curves` | Điểm điều khiển cục bộ của mọi `PathData` đang sống, cấp phát bằng free list (offset allocator) | Giữ qua frame, ghi theo khoảng bẩn |
| `path_jobs` | Mỗi path cần bin lại: offset curve, ma trận thiết bị 2×3 (tương đối camera, xem 5.2), fill rule, stroke style, rect hiển thị (giao với clip và viewport), offset vào `segments`/`tiles` | Ghi mỗi frame, chỉ cho path cần bin lại |
| `segments` | Đoạn thẳng thiết bị `(p0, p1)` sau flatten/stroke, kèm `y_edge` như vello | Vùng theo path, giữ qua frame khi path không đổi |
| `tile_seg_refs` | Danh sách đoạn theo tile | Như trên |
| `path_tiles` | Instance vẽ: `rect` (tile hoặc dải tile gộp), `seg_start`, `seg_count`, `backdrop: i32`, `paint_id`, `clip_id`, cờ `solid` | Như trên; khoảng cố định do CPU giữ chỗ |

Mỗi path có một **khoảng giữ chỗ** trong `segments`, `tile_seg_refs`, `path_tiles`, kích thước là cận trên do CPU
tính (3.3). Phần thừa của `path_tiles` được ghi instance rỗng (rect diện tích 0), vertex shader loại ngay. Nhờ vậy
draw call dùng `instance_range` biết trước, không cần `draw_indirect`, không phá batch và không đọc ngược.

### 3.3 Cận trên tính trên CPU (không tràn, không đọc ngược)

- Số đoạn của một curve sau flatten với dung sai `tol` (thiết bị): công thức Wang
  `n = ceil(sqrt(s * W / (8 * tol)))` với `W` là hằng số Wang đã lưu, `s` là scale lớn nhất của ma trận. Mỗi frame chỉ
  nhân, không duyệt điểm.
- Stroke: số đoạn ≤ 2 × (đoạn của đường giữa) + đoạn của join và cap (số đoạn của cung tròn bán kính `w/2` ở dung sai
  `tol`, nhân số đỉnh). Cận này lỏng nhưng rẻ.
- Số tile ≤ min(số tile của bbox thiết bị đã giao clip, Σ_đoạn (|dx|/16 + |dy|/16 + 2)) + số hàng tile (dải đặc).
- Dung sai flatten mặc định **1/8 px thiết bị** (Skia tessellation dùng độ chính xác 1/4 px). Tốn hơn một chút số đoạn,
  bù lại không thấy gấp khúc ở đường cong lớn khi zoom.

### 3.4 Các pass mỗi frame

Một `CommandEncoder`, trước render pass chính:

1. **`flatten`** (compute, một thread mỗi curve): biến đổi về thiết bị, chia theo Wang (hoặc phép xấp xỉ parabola
   tích phân của Levien để ít đoạn hơn ở cùng dung sai), ghi đoạn vào khoảng của path bằng prefix sum số đoạn trong
   workgroup. Đoạn nằm hẳn ngoài rect hiển thị bị bỏ nhưng winding của nó vẫn phải tính (đoạn bên trái vùng hiển thị góp
   backdrop; vello xử lý điều này qua "culled windings", `vello_common/src/tile.rs:45-151`).
2. **`stroke`** (compute, gộp vào flatten khi path là stroke): mở rộng stroke theo Levien & Uguray, "GPU-friendly
   Stroke Expansion" (2024): offset curve xấp xỉ bằng cung/đường Euler rồi flatten, join và cap sinh trực tiếp; kết
   quả là đường bao kín fill bằng nonzero. Dash cắt theo độ dài cung trước khi mở rộng.
   - Bài báo (HPG 2024, https://arxiv.org/abs/2405.00127): mở rộng song song hoàn toàn trong compute, đầu ra là đoạn
     thẳng hoặc cung; dùng cung giảm thời gian tới 2 lần (cảnh *waves*: 475.855 đoạn thẳng thành 181.229 cung; 3,09 ms
     trên M1 Max). Giới hạn tác giả nêu: buffer cấp phát trước, dash làm trên CPU, thước đo sai số theo kinh nghiệm.
   - Mình xuất đoạn thẳng (rasterizer chỉ nhận đoạn thẳng), dash làm trong compute theo độ dài cung, và buffer giữ chỗ
     theo cận trên của CPU (3.3), nên hai giới hạn đầu không còn.
   - Flatten quadratic theo Levien: https://raphlinus.github.io/graphics/curves/2019/12/23/flatten-quadbez.html ;
     đường song song bằng Euler spiral: https://raphlinus.github.io/curves/2021/02/19/parallel-curves.html .
3. **`bin`** (compute, một thread mỗi đoạn): DDA qua các tile 16×16 mà đoạn chạm (như `path_tiling.wgsl`), `atomicAdd`
   đếm đoạn mỗi tile, ghi delta winding ở mép trên tile.
4. **`backdrop`** (compute, một workgroup mỗi hàng tile của path): prefix sum delta winding theo hàng → backdrop mỗi
   tile (như `backdrop.wgsl`).
5. **`compact`** (compute): tile có đoạn → instance cạnh; chuỗi tile liền nhau không có đoạn mà backdrop "được tô" theo
   fill rule → một instance dải đặc (`solid`); tile rỗng bỏ. Scatter danh sách đoạn theo tile. Phần còn lại của khoảng
   giữ chỗ ghi instance rỗng.

Render pass chính vẽ instance path theo thứ tự paint, xen với các primitive khác:

- **Vertex:** đặt quad theo `rect`, kẹp với clip chữ nhật (mục 6.7 điểm 7).
- **Fragment:**
  - `solid`: coverage = 1, chỉ còn paint và clip.
  - cạnh: `area = backdrop`, rồi với mỗi đoạn cộng phần diện tích bên phải đoạn trong ô pixel cộng `y_edge`
    (`fine.wgsl:1019-1049`), dừng sớm khi đoạn đã sắp xếp vượt qua pixel (sắp theo `min x` trong `compact`, như GPUI
    `shaders.wgsl:1277`); áp fill rule: nonzero `min(|a|, 1)`, even-odd `|a - 2·round(a/2)|` (`fine.wgsl:1051-1060`).
  - Nhân coverage với paint (gradient OKLab hiện có, thêm radial và conic), clip bo góc (bảng clip), opacity của
    effect node.
- **Hairline:** stroke có độ rộng thiết bị < 1 px được mở rộng ở 1 px rồi nhân alpha bằng độ rộng, như Skia
  ("modulate hairline alpha"), để nét 0,5 px không biến mất hay nhấp nháy khi zoom.

### 3.5 Khi nào bin lại, khi nào giữ

Khoá cache của một path đã bin: `(PathId, version, style, ma trận tuyến tính 2×2 chính xác, phần lẻ của tịnh tiến,
rect hiển thị)`.

- Path và style không đổi, ma trận tuyến tính không đổi, tịnh tiến đổi **số nguyên** pixel thiết bị, rect hiển thị
  mới vẫn nằm trong rect đã bin (bin dư một lề, ví dụ nửa viewport): **không làm gì**, vertex shader cộng offset. Đây là
  trường hợp scroll và pan ở DPR nguyên.
- Tịnh tiến lẻ hoặc ma trận tuyến tính đổi (zoom, xoay): chạy lại `flatten → compact` cho path đó. Toàn bộ chạy trên
  GPU; CPU chỉ ghi một `path_job`.
- Nhiều lần dùng cùng một path ở cùng ma trận tuyến tính và cùng phần lẻ (icon lặp trong danh sách): **dùng chung**
  một bản bin, mỗi chỗ vẽ chỉ là một offset. Không cần atlas icon nữa.
- Tile có quá nhiều đoạn (ví dụ > 64, chart dày đặc): `compact` chia tile đó thành 4 tile 8×8; vẫn quá thì cho phép
  fragment lặp dài. Ngưỡng là con số đo bằng bench, không phải giới hạn đúng sai.

### 3.6 Chất lượng: cách giữ "bằng hoặc hơn Chrome"

- Oracle CPU trong test: raster cùng path bằng tích phân diện tích chính xác (cắt đa giác với ô pixel, `f64`). So từng
  pixel: sai số ≤ 1/255 + sai số flatten. Chạy trên tập path khó: tự cắt, even-odd lồng nhau, sliver mảnh hơn pixel,
  cubic có cusp, path cực lớn bị cắt bởi viewport, stroke miter rất nhọn, hairline.
- Verdict với shadcn-vue trong Chrome: chart (`crates/shadcn/src/chart.rs`), icon Lucide ở 16/20/24 px, tooltip arrow.
  Khác biệt nào tốt hơn (ví dụ đường cong mịn hơn nhờ dung sai 1/8 px) ghi vào `verdict/better.tsv`.
- Gradient: dither 1/255 theo nhiễu xanh (blue noise) trước khi lượng tử để không thấy dải, như Skia dither gradient.
- Không gian trộn coverage: cùng quyết định với chữ (mục 7.3 của research): trộn trong sRGB như Chrome, trừ khi so cạnh
  nhau cho thấy cách khác tốt hơn.

### 3.7 Vì sao không chọn các phương án còn lại

- **vello compute nguyên khối:** chất lượng tương đương, nhưng là renderer thứ hai với thứ tự vẽ riêng, dựng lại cả
  cảnh mỗi frame, buffer bump tràn được. Mình lấy thuật toán, bỏ kiến trúc.
- **vello_gpu / sparse strips:** coverage tính trên CPU; zoom liên tục ở canvas thì CPU raster lại mọi path mỗi frame.
  Skia đang thử cùng hướng (`kCPUSparseStripsMSAA8`, `Device.cpp:2297-2303`), nhưng với MSAA8, kém hơn diện tích.
- **GPUI (bin CPU + Slug trên curve):** rất gần thiết kế đích, nhưng bin trên CPU và coverage xấp xỉ. Mình đổi hai chỗ
  đó: bin trên GPU, coverage diện tích.
- **Stencil-then-cover + MSAA:** chất lượng thấp hơn với UI; cần MSAA attachment cho mọi target (Skia buộc phải kiểm
  `getCompatibleMSAASampleCount`, `Device.cpp:474-480`).
- **lyon + fringe, Loop–Blinn:** CPU tessellate lại khi zoom, AA không chính xác ở chi tiết mảnh, path tự cắt khó.
- **Atlas mask:** tốn bộ nhớ và quản lý cấp phát mỗi frame khi zoom; với coverage tính trong fragment thì không cần.

---

## 4. Chữ bằng đường cong trên GPU (Slug)

### 4.1 Thuật toán (Lengyel, JCGT 2017; bằng sáng chế đưa vào public domain 2026-03-17)

Nguồn: `references/slug/README.md`, `SlugPixelShader.hlsl`, `SlugVertexShader.hlsl` (bản sao của
https://github.com/EricLengyel/Slug, giấy phép MIT/Apache-2.0, yêu cầu ghi công khi phân phối); bài báo
https://jcgt.org/published/0006/02/02/ ; cập nhật https://terathon.com/blog/decade-slug.html .

- **Bằng sáng chế:** US 10,373,352 (cấp 2019, lẽ ra hết hạn 2038) được dâng "vĩnh viễn, không huỷ ngang" vào public
  domain từ 2026-03-17; Terathon nộp mẫu SB/43 của USPTO để từ bỏ phần thời hạn còn lại (bài "A Decade of Slug").
- **Thay đổi 2026 so với bài báo 2017** (cùng bài blog): bỏ "band split" (tách ở trung vị, làm tăng phân kỳ, chậm ở cỡ
  nhỏ); texture band từ 4 kênh còn 2; thêm dynamic dilation thay hằng số nới cố định; bỏ supersampling thích ứng; emoji
  màu là các glyph xếp chồng. Root eligibility và cách tính winding "gần như y nguyên".
- **Chi phí đo trong bài báo:** 2 Mpx chữ ở 32 ppem trên GTX 1060 mất 1,1 ms với Arial, khoảng 40 lần shader atlas dựng
  sẵn (26 µs); 13,3 ms với font Wildwood (546 curve mỗi glyph). Chi phí tỉ lệ với số curve mỗi band. Đây là lý do chữ
  UI tĩnh vẫn đi atlas (4.3).

- **Dữ liệu mỗi glyph, không phụ thuộc cỡ:** outline thành các quadratic Bézier (cubic phải đổi sang quadratic trước,
  hb-gpu có `hb-gpu-cu2qu.hh`, Makepad dùng dung sai 0,05 và tối đa 12 lần chia, `makepad/libs/font_core/src/slug.rs:10-11`).
  - Texture/buffer đường cong: hai texel mỗi curve; curve kế tiếp dùng chung texel cuối (README "Tips").
  - Band ngang và band dọc cùng độ dày; số band chọn để cực tiểu số curve lớn nhất trong một band; band chồng nhau một
    epsilon ~1/1024 em; curve trong band ngang sắp giảm dần theo `max x` (band dọc theo `max y`) để thoát sớm. Đường
    thẳng ngang không đưa vào band ngang, thẳng dọc không đưa vào band dọc.
- **Fragment:** chọn band ngang theo `y`, band dọc theo `x` (`SlugPixelShader.hlsl:152-156`); với mỗi curve trong
  band:
  - "root code" từ bit dấu của ba toạ độ y tương đối, tra bảng `0x2E74` (`:17-31`) để biết nghiệm nào được tính, không
    rẽ nhánh theo hình học;
  - giải phương trình bậc hai (`SolveHorizPoly`, `:34`), đổi khoảng cách ra pixel bằng `pixelsPerEm`, cộng winding phân
    số `saturate(x + 0.5)`;
  - thoát sớm khi curve đã nằm hẳn bên trái pixel.
  - Tia dọc làm tương tự; hai kết quả trộn theo trọng số khoảng cách cắt gần nhất (`CalcCoverage`, `:96-135`); có biến
    thể even-odd và `SLUG_WEIGHT` (căn bậc hai để chữ đậm hơn).
- **Vertex:** "dynamic dilation" (`SlugVertexShader.hlsl:47-87`): nới quad của glyph đúng nửa pixel theo pháp tuyến,
  tính bằng Jacobian của toàn bộ phép chiếu, nên mọi transform (xoay, phối cảnh) đều có đủ viền AA mà không tô thừa.
- **Không hinting:** README gợi ý chọn cỡ chữ để `cỡ × sCapHeight` là số nguyên pixel, cho mép trên dưới của nhiều glyph
  khớp lưới.

### 4.2 Hiện thực có sẵn để đối chiếu

- **hb-gpu (HarfBuzz 14, 2026, Behdad Esfahbod):** Slug viết sẵn bằng WGSL/GLSL/MSL/HLSL
  (`references/harfbuzz/src/hb-gpu-fragment.wgsl`, `_hb_gpu_calc_root_code` dùng cùng `0x2E74`), dữ liệu là
  `storage array<vec4<i32>>` (một buffer, không texture). Bộ mã hoá `hb_gpu_draw_encode` lượng tử toạ độ 16 bit với 4
  đơn vị mỗi bước (`hb-gpu.h:145-160`). Có `hb-gpu-paint` cho glyph màu (COLR). Giấy phép kiểu MIT cũ, port được nếu giữ
  thông báo.
- **Makepad:** dùng Slug cho **mọi** cỡ chữ theo mặc định (`slug_min_dpxs_per_em: 0.0`,
  `makepad/draw/src/text/fonts.rs:119`, `should_use_slug_glyph` ở `:225`), atlas chỉ cho glyph màu/bitmap
  (`draw/src/shader/draw_text.rs:472-490`). Ghi chú quan trọng: đường có band "đã cho thấy lỗi đúng sai ở một số trình
  biên dịch shader", nên chữ duyệt toàn bộ curve của glyph, một vòng cho cả hai tia
  (`platform/script/resources/glyph_coverage.splash:283-289`). Kho curve 2048×128 texel, loại bỏ theo tuổi
  (`platform/hal/src/font/service.rs:28-30`, `atlas.rs:358`).
- **GPUI:** chép công thức trộn hai tia của Slug cho path (`gpui_wgpu/src/shaders.wgsl:1210-1214`, `:1286-1290`, ghi rõ nguồn).
- **glifo (vello):** atlas bitmap đến 128 ppem (`references/vello/glifo/src/atlas/cache.rs:69`), trên đó vẽ outline;
  chỉ cache khi transform đồng dạng không xoay.

### 4.3 Thiết kế đích cho chữ

**Dữ liệu:**
- `GlyphCurves` khoá `(font_id, glyph_id, variation_coords)`: quadratic đã chuẩn hoá theo bbox glyph, band ngang/dọc
  (số band chọn theo thuật toán cực tiểu max), sắp theo `max x`/`max y`. Lưu trong một storage buffer `glyph_curves`
  cấp phát bằng free list, loại bỏ theo tuổi khi đầy (không xoá hết rồi gấp đôi).
- Instance chữ Slug ~32 byte: vị trí baseline (tương đối camera hoặc node), `glyph_record` (offset band, số band, bbox
  em), màu hoặc `paint_id`, `transform_id`, `clip_id`, `font_size_px`.
- Biến thể trục (`opsz`, `wght`): khoá theo toạ độ trục đã lượng tử; skrifa cho outline ở toạ độ đó.

**Shader:** port hb-gpu WGSL (đã ở dạng storage buffer, hợp wgpu) thay vì viết lại từ HLSL. Viết thêm:
- dilation theo Jacobian của transform node (không chỉ scale), để chữ xoay trong canvas có viền đúng;
- hai biến thể pipeline dựng sẵn: có band và duyệt toàn bộ curve. Mặc định có band; trên adapter mà test so sánh hai
  biến thể thấy lệch (lỗi trình biên dịch như Makepad gặp), dùng biến thể duyệt toàn bộ. Phát hiện lúc khởi động bằng
  một glyph kiểm tra render và đọc ngược một lần.

**Khi nào dùng Slug, khi nào bitmap:**

| Trường hợp | Đường vẽ | Lý do |
| --- | --- | --- |
| Chữ UI tĩnh, transform chỉ tịnh tiến (hoặc scale nguyên theo DPR), ppem ≤ 128 | Atlas bitmap (4 bin subpixel ngang) | Rẻ nhất mỗi pixel; giữ quy tắc Blink (ADR-0005), gamma/contrast đã chỉnh |
| ppem thiết bị > 128 | Slug | Theo trần của glifo; bitmap lớn tốn atlas |
| Transform có xoay, nghiêng, phối cảnh | Slug | Bitmap xoay bị mờ; Slug + dilation Jacobian đúng ở mọi góc |
| Trong canvas zoom (camera không phải identity) | Slug, cả lúc đứng yên | Không đổi đường vẽ giữa lúc zoom và lúc dừng, nên không "nhảy" chữ; không raster lại theo cỡ |
| Đang animate scale (transition, popover phóng) | Slug suốt animation, về bitmap khi animation kết thúc và scale = 1 | Animation ngắn, ít chữ; điểm chuyển là khi đứng yên |
| ppem thiết bị < ~3 px trong canvas | "Greeking": mỗi dòng thành một dải xám (LOD, mục 5.5) | Slug và bitmap đều vô nghĩa ở cỡ này, mà tốn |
| Emoji bitmap (sbix, CBDT) | Atlas màu, lấy mẫu có mipmap khi thu nhỏ | Không có outline |
| COLR v0/v1 | Mỗi lớp là một glyph Slug có màu; gradient COLRv1 dùng paint của path renderer | Giữ vector khi zoom |

Rủi ro "nhảy" khi đổi từ Slug về bitmap ở cuối animation: bitmap có hinting/gamma, Slug thì không. Giải pháp: chữ
nằm trong subtree đang animate scale dùng cùng gamma/contrast cho cả hai đường (áp hàm `apply_contrast_and_gamma` lên
coverage của Slug), và nếu chọn bật hinting cho chữ 1x thì đo bằng verdict xem bước chuyển có thấy được không.

---

## 5. Canvas vô hạn

### 5.1 Camera trong property tree

- Thêm loại node `Camera` vào transform tree (mục 6.7 điểm 1): `center: (f64, f64)` (toạ độ thế giới), `zoom: f64`,
  `rotation: f64`. Nó tổng quát hoá scroll node: scroll là camera chỉ có tịnh tiến.
- Pan, zoom, xoay chỉ **ghi entry camera** và các entry "ô neo" con của nó (5.2). Không layout lại, không ghi lại chunk
  (đúng nguyên tắc `NeedsProperty`).
- Hit test làm trên CPU bằng `f64`: điểm con trỏ → thế giới qua nghịch đảo camera, rồi truy vấn cây AABB (5.3).
- **Không snap pixel bên trong camera không đơn vị.** ADR-0006 snap cạnh hộp khi paint; dưới zoom liên tục, snap làm
  hình rung từng frame. Quy tắc: snap chỉ khi transform tích luỹ là tịnh tiến + scale bằng DPR. Bên trong canvas đang
  zoom thì để toạ độ phân số, AA lo phần mép.

### 5.2 Độ chính xác ở zoom cực lớn

Vấn đề: `f32` có 24 bit mantissa. Một điểm ở toạ độ thế giới 10⁶ có bước lượng tử ~0,06 đơn vị; zoom 1000× thì sai 60
px.

Tham chiếu: Ohlarik, "Precisions, Precisions" (2008, https://help.agi.com/AGIComponents/html/BlogPrecisionsPrecisions.htm):
float có ~7 chữ số, bước 1 cm chỉ đúng tới 131.071 m. RTC (relative to center) đúng khi đỉnh nằm trong ~131 km quanh
tâm; RTE trên CPU cần vertex buffer động; RTE trên GPU tách mỗi double thành phần cao (bội của 65.536) và phần thấp,
shader trừ riêng từng phần với mắt, sai số tệ nhất ~1,35 cm. Cesium hiện thực RTE trên GPU trong
`czm_translateRelativeToEye`. Kỹ thuật double-float (DSFUN90) có trong bài RTE của Speckle
(https://v1.speckle.systems/blog/improving-speckles-rte-implementation) và https://prideout.net/emulating-double-precision .

Cách làm của mình (RTC theo ô, tính phần `f64` trên CPU):

- Thế giới chia thành **ô neo** (lưới thưa, ví dụ 4096 đơn vị). Mỗi item canvas lưu `anchor: (i64 ô, i64 ô)` + vị
  trí `f32` cục bộ trong ô; hình học của item (`PathData`, chữ) là `f32` tương đối với gốc item.
- Mỗi frame, CPU tính cho **mỗi ô đang thấy** một ma trận `f32` tương đối camera:
  `T_ô = (gốc_ô − camera.center) · zoom` tính bằng `f64`, rồi mới ép `f32`. Giá trị này nhỏ (cỡ viewport) nên chính xác.
  GPU chỉ thấy ma trận ô (một entry transform mỗi ô) và toạ độ cục bộ nhỏ.
- Sai số còn lại tỉ lệ với **kích thước item** × zoom: `kích_thước · 2⁻²⁴ · zoom` px. Giữ dưới 1/64 px nghĩa là
  `kích_thước · zoom < 2¹⁸`.
  - Item vượt ngưỡng (một path dài cả thế giới, zoom sâu vào một góc của nó): CPU giữ bản `f64` gốc và **neo lại** phần
    đang thấy quanh một gốc mới gần camera (chỉ các curve trong vùng thấy, lấy qua BVH đoạn của path). Đây là sự kiện
    hiếm, chỉ ở zoom cực lớn.
- Không cần double giả lập (hai `f32`, DSFUN90) trong shader: mọi phép `f64` nằm trên CPU, mỗi frame chỉ cho số ô đang
  thấy. Lưới nền vô hạn (grid) là ngoại lệ duy nhất cần tính trong shader: truyền `fract(center / bước_lưới)` đã tính
  bằng `f64` thay vì toạ độ tuyệt đối.
- Path đã bin dùng ma trận thiết bị tương đối camera (3.2), nên flatten và coverage vẫn trong khoảng số nhỏ.
- Slug tính trong không gian em của từng glyph, nên chính xác ở mọi zoom; chỉ vị trí baseline cần đi qua ô neo.

### 5.3 Culling và chỉ mục không gian

- **Cây AABB động** (kiểu `b2DynamicTree` của Box2D): AABB "béo" thêm một lề, nên item di chuyển ít không phải cập
  nhật cây; chèn/xoá O(log n), cân bằng bằng xoay cây. Dùng chung cho culling, hit test, chọn vùng (marquee).
- tldraw dùng R-tree (RBush) trong `SpatialIndexManager`, cập nhật từng phần theo diff lịch sử của store, "tối ưu cho
  truy vấn culling viewport"; shape ngoài viewport bị `display:none`, shape có thể từ chối qua `canCull`
  (https://tldraw.dev/sdk-features/culling, có từ v4.4.0). Đây là bằng chứng R-tree cập nhật dần đủ dùng cho canvas.
  Mình vẫn chọn cây AABB động: lề "béo" làm phần lớn thao tác kéo không chạm cây, còn R-tree chèn/xoá mỗi lần item đổi
  bounds. Hai cấu trúc cùng độ phức tạp truy vấn; bench quyết định nếu có nghi ngờ. Lưới đều bị loại vì kích thước item
  trải nhiều bậc độ lớn khi zoom.
- Mỗi frame: truy vấn AABB thế giới của viewport (nới thêm lề tải trước theo hướng và vận tốc pan) → tập item thấy
  được. So với tập frame trước để chỉ thêm/bớt draw, không ghi lại chunk của item vẫn thấy.
- **Thứ tự z:** khoá phân số (fractional index, như Figma) trên mỗi item, giữ cấu trúc sắp xếp tăng dần để vẽ đúng thứ
  tự mà không sắp lại toàn bộ.
- Path dài (polyline bản đồ, chart nhiều điểm): giữ thêm BVH theo nhóm curve bên trong path để chỉ flatten phần thấy.

### 5.4 Hai chế độ vẽ: thẳng và tile cache

**Vẽ thẳng (mặc định):** mỗi frame vẽ mọi item thấy được bằng pipeline chung. Pan ở DPR nguyên không raster lại path
(3.5); zoom bin lại path trên GPU; chữ Slug không tốn gì thêm. Chất lượng tốt nhất: luôn nét đúng zoom hiện tại.

**Tile cache (khi cảnh quá nặng):** dùng khi chi phí ước lượng của tập thấy được (số đoạn, số tile path, số glyph)
vượt ngân sách frame, có trễ (hysteresis) để không đổi qua lại.

- Chromium (để đối chiếu):
  - `default_tile_size` 256; Mac và ChromeOS dùng 512 khi DSF ≥ 2; Android 384 hoặc 512
    (`third_party/blink/renderer/platform/widget/compositing/layer_tree_settings.cc`).
  - GPU raster: tile rộng theo `gpu_raster_max_texture_size`, cao bằng 1/4 (hoặc 1/2, 1) chiều cao đó, làm tròn bội 32,
    tối thiểu `min_height_for_gpu_raster_tile` 256 (`cc/layers/tile_size_calculator.cc`, `cc/trees/layer_tree_settings.h`).
  - Vùng quan tâm 3000 px, skewport (tải trước theo vận tốc) 2000 px (`cc/base/features.h`,
    `kDefaultInterestAreaSizeInPixels`); thử thu nhỏ vùng này đã bị tắt năm 2024 vì tăng checkerboard.
  - `skewport_target_time_in_seconds` 1,0 (0,2 với GPU raster), `max_preraster_distance_in_screen_pixels` 1000,
    `scheduled_raster_task_limit` 32.
  - Nguồn: https://chromium.googlesource.com/chromium/src/+/refs/heads/main/ cộng các đường dẫn trên.
- Mình: tile vuông 512 px thiết bị (canvas pan hai chiều như bản đồ, không chủ yếu cuộn dọc như trang web), đánh địa
  chỉ quadtree `(mức, x, y)` với mức `L` ứng zoom `2^L`. Vùng tải trước theo tinh thần skewport của Chromium: lề cố định
  cộng phần kéo dài theo vận tốc pan.
- **Đang zoom:** lấy tile ở mức gần nhất, scale trong khoảng `[0,71; 1,41)` khi composite (lọc tuyến tính). Khi zoom
  dừng (hết cử chỉ hoặc một frame không đổi), raster tile ở **đúng** zoom hiện tại (không làm tròn về luỹ thừa 2), như
  Chromium đổi raster scale khi pinch kết thúc. Trong lúc pinch, Chromium chỉ bước raster scale tối đa 2 lần về phía
  scale lý tưởng (`kMaxScaleRatioDuringPinch = 2.0`) và bám vào tiling sẵn có nếu lệch dưới 1,2 lần
  (`kSnapToExistingTilingRatio = 1.2`), trần `kMaxIdealContentsScale = 10000` (`cc/layers/picture_layer_impl.cc`). Mình
  lấy cùng hai hằng số làm điểm khởi đầu.
- **Thiếu tile:** vẽ tile mức thô hơn phóng lên (như bản đồ), không bao giờ để ô trống/caro. Một tile mức thấp chụp
  toàn cảnh luôn giữ làm lưới an toàn cuối.
  - Đây là chỗ mình khác Chromium có chủ ý: Chromium đã xoá tiling low-res như code chết ngày 2025-06-23 (commit
    `868290b`), nên khi thiếu tile thì checkerboard. Trang web cuộn theo một chiều với vùng quan tâm 3000 px ít khi thiếu;
    canvas zoom ra nhanh thì thiếu cả màn hình, nên tile thô thay thế là cần thiết.
- **Figma:** bài 2015 của Evan Wallace (https://www.figma.com/blog/building-a-professional-design-tool-on-the-web/) chỉ
  nói engine WebGL "tile-based" tự viết, C++ dùng float 32 bit, chê HTML/SVG vì "tessellate lại sau mỗi lần đổi
  scale"; không có chi tiết tile khi zoom/pan hay độ chính xác. Bài 2025 về WebGPU
  (https://www.figma.com/blog/figma-rendering-powered-by-webgpu/): draw nhận tham số tường minh, GLSL dịch sang WGSL qua
  naga, uniform của nhiều draw upload một lần lúc `submit()`, cache bind group, có thể lùi về WebGL giữa phiên; dự định
  compute cho blur, MSAA, RenderBundle. Không có nguồn sơ cấp nào của Figma về tile khi zoom, nên thiết kế ở đây dựa
  trên Chromium và engine bản đồ, không dựa trên Figma.
- **Raster có ngân sách:** mỗi frame raster tối đa N ms tile, ưu tiên từ giữa viewport ra ngoài, rồi tải trước theo
  hướng pan (dự đoán theo vận tốc).
- **Invalidate:** item đổi → rect thế giới hỏng → đánh dấu tile giao với rect ở mọi mức (lười: tăng epoch, tile kiểm
  epoch khi dùng).
- **Item đang tương tác** (đang kéo, đang sửa, đang animate): đưa ra khỏi tile và vẽ thẳng trên một lớp sống. Để giữ
  thứ tự z khi item đó nằm giữa ngăn xếp, tile của vùng bị ảnh hưởng tách làm hai tập: "dưới item" và "trên item", chỉ
  trong lúc tương tác.
- Bộ nhớ: ngân sách byte, LRU theo frame dùng gần nhất, như pool layer (mục 6.7 điểm 15).
- Tile được raster bằng **cùng** renderer, vào texture tile với camera của tile; không có đường raster riêng.

### 5.5 Mức chi tiết (LOD)

Theo kích thước chiếu lên màn hình của mỗi item:

| Kích thước chiếu | Vẽ gì |
| --- | --- |
| < 0,5 px | Bỏ, nhưng cộng màu trung bình vào một "bụi" theo tile nếu nhiều item nhỏ (để cảnh thu nhỏ không trống) |
| 0,5–4 px | Hình chữ nhật màu trung bình của item |
| Chữ < ~3 px ppem | Greeking: mỗi dòng một dải |
| Path rất nhiều điểm | Bản đơn giản hoá (Douglas–Peucker hoặc Visvalingam) dựng sẵn theo mức, chọn theo dung sai thiết bị |
| Còn lại | Đầy đủ |

Dung sai flatten tự co giãn theo zoom (3.3), nên đường cong luôn mịn mà không phải chọn mức tay.

### 5.6 Thuật toán mỗi frame của canvas

1. Lấy mẫu lại input ở đầu frame (pointer, wheel, pinch) → cập nhật camera (`f64`).
2. Tính AABB thế giới của viewport (nới lề tải trước) → truy vấn cây AABB → tập thấy được; chọn LOD từng item.
3. So tập thấy được với frame trước → thêm/bớt draw; item vẫn thấy giữ nguyên chunk.
4. Tính ma trận tương đối camera cho mỗi ô neo đang thấy (`f64` → `f32`), ghi vào bảng transform.
5. Chọn chế độ (vẽ thẳng hoặc tile) theo chi phí ước lượng.
6. Vẽ thẳng: với mỗi path thấy được, kiểm khoá cache (3.5); path cần bin lại thành `path_job`, CPU tính cận trên và giữ
   chỗ. Tile: lập danh sách tile thiếu/cũ theo ưu tiên trong ngân sách.
7. Encode: compute `flatten/stroke → bin → backdrop → compact` cho mọi `path_job`; (chế độ tile) render pass raster các
   tile mới; render pass chính vào canvas bền vững (SDF quad, path tile, Slug, ảnh, tile cache theo thứ tự).
8. Damage: camera đổi → hỏng cả viewport của canvas; ngoài ra hợp bounds của item đổi. Blit ra surface, present.

---

## 6. Xung đột với kế hoạch hiện tại và cách giải

| Kế hoạch (research mục 6, 7; AGENTS.md) | Xung đột | Giải |
| --- | --- | --- |
| 6.7 điểm 11: fill và path phức tạp vẫn raster CPU (tiny-skia), cache theo hash | Thay hoàn toàn bằng path renderer GPU | Bỏ `gpu/raster.rs`, `ShapeRaster`, `shape_raster_key`; tiny-skia không còn trong đường vẽ. `Renderer::capture` trả kiểu ảnh của mình (RGBA8 + kích thước) thay `tiny_skia::Pixmap` |
| 6.7 điểm 11: stroke động bằng SDF capsule | Vẫn đúng cho đoạn thẳng đơn lẻ; stroke tổng quát đi qua path renderer | Builder nhận diện đoạn thẳng đơn, cung tròn → SDF; còn lại → path |
| 6.7 điểm 10: atlas cho shape raster và icon | Icon và shape không còn là bitmap | Atlas chỉ còn glyph bitmap, emoji, ảnh nhỏ |
| 6.7 điểm 1: transform tree `f32` | Camera cần `f64` | Node `Camera` giữ `f64`; GPU nhận ma trận ô neo `f32` tương đối camera |
| ADR-0006: snap cạnh khi paint | Snap làm rung khi zoom liên tục | Snap chỉ khi transform tích luỹ là tịnh tiến + scale DPR (cần ADR mới bổ sung ADR-0006) |
| 6.7 điểm 9: mọi pipeline dựng sẵn | Thêm 5 compute pipeline + 2 biến thể Slug + pipeline path tile | Dựng tất cả lúc khởi động, như hiện có |
| `gpu/mod.rs:267` xin `downlevel_defaults` | Compute path cần ≥ 8 storage buffer mỗi stage và `DownlevelFlags::COMPUTE_SHADERS` | Xin `Limits::default()` (giới hạn WebGPU chuẩn) và kiểm downlevel flags khi chọn adapter; báo lỗi rõ nếu thiếu |
| ADR-0011: renderer vẽ một scene trên GPU, CI lavapipe | Compute và storage buffer cần có trên lavapipe | lavapipe (Vulkan) hỗ trợ compute; backend GL của wgpu chỉ có compute với GLES 3.1+, WebGL2 thì không. Chấp nhận: desktop là Metal/Vulkan/DX12 |
| 7.3: Slug "là phương án" | Thành đường vẽ chính cho chữ bị biến đổi và canvas | ADR mới: "gui vẽ path và chữ biến đổi bằng đường cong trên GPU" |
| 6.7 điểm 4: layer offscreen theo trường hợp | Tile cache canvas là một loại layer mới | Layer quyết định theo chi phí như mục 5.4, cùng pool và ngân sách byte |
| 6.7 điểm 12: damage | Pan/zoom làm hỏng cả viewport canvas | Đúng như thiết kế; tile cache làm composite rẻ |
| Prim uber 256 byte | Path tile và Slug cần instance gọn riêng | Khớp hướng 6.7 điểm 6 (instance có kiểu); path tile ~48 byte, glyph Slug ~32 byte |

---

## 7. Rủi ro

- **Độ phức tạp compute:** năm pass, atomic, prefix sum; lỗi khó thấy. Giảm bằng: bản CPU tham chiếu của từng pass
  (cùng thuật toán, Rust thuần) chạy trong test, so buffer đầu ra từng phần tử; oracle diện tích `f64`; test "tăng dần
  bằng dựng lạnh" cho cache bin.
- **Trình biên dịch shader khác nhau:** Makepad đã gặp lỗi đúng sai ở đường band của Slug trên một số trình biên dịch
  (`glyph_coverage.splash:283-285`). Giảm bằng hai biến thể dựng sẵn và kiểm lúc khởi động (4.3); CI chạy test ảnh trên
  lavapipe và Metal.
- **Fragment đắt ở tile dày đặc:** tile có hàng trăm đoạn (chart dày, chữ nhỏ dạng path) làm fragment lặp dài. Giảm
  bằng chia tile 8×8 (3.5), LOD đơn giản hoá, đo bằng bench.
- **Cận trên lỏng:** giữ chỗ quá nhiều instance rỗng tốn vertex shader và bộ nhớ. Đo tỉ lệ dùng thật/giữ chỗ trong
  devtools; nếu thường < 25%, thêm bước đếm chính xác trên GPU rồi `draw_indirect` theo nhóm path liền nhau.
- **Conflation artifact** ở cạnh chung giữa hai path (giống Chrome): không phải lỗi so với tham chiếu, ghi vào verdict.
- **Slug và bitmap lệch nhau** ở điểm chuyển cuối animation: đo bằng verdict, cùng gamma cho hai đường.
- **Neo lại hình học ở zoom cực lớn:** đường code hiếm chạy, dễ hỏng âm thầm. Test riêng: zoom 10⁶ vào một điểm của
  path dài, so với oracle `f64`.
- **Tile cache:** độ trễ hiện tile mới, nhoè khi đang zoom, phức tạp khi tách "trên/dưới item đang kéo". Chế độ vẽ thẳng
  là mặc định nên rủi ro này chỉ chạm cảnh rất lớn.
- **Mất backend GL/WebGL:** chấp nhận theo AGENTS.md ("best design now"); ghi trong ADR.
- **hb-gpu và Slug còn mới:** API hb-gpu ở mức 14.x có thể đổi; mình chỉ port shader và định dạng ý tưởng, không phụ
  thuộc thư viện C.

---

## 8. Kiểm chứng

- Mỗi pass compute có bản CPU tham chiếu; test so đầu ra.
- Oracle diện tích `f64`; sai số tối đa theo pixel trên bộ path khó (3.6).
- Property test có seed: path ngẫu nhiên, transform ngẫu nhiên; "bin lại sau khi đổi transform" bằng "bin lạnh".
- Verdict: chart, icon, tooltip, chữ zoom (Chrome dùng `transform: scale` trên chữ làm tham chiếu).
- Bench: số path và đoạn tăng dần; canvas 10⁴, 10⁵ item ở zoom liên tục; đo ms GPU mỗi pass bằng timestamp query.
- Stress: pan/zoom ngẫu nhiên kéo dài, kiểm không rò bộ nhớ tile/curve và không frame nào thiếu tile (luôn có tile
  thô thay).

---

## 9. Nguồn

Mã nguồn trong `references/`:
- `vello/research/vello_shaders/shader/fine.wgsl:1011-1061` (diện tích), `:146-510` (MSAA), `shared/config.wgsl:46-47`
  (tile 16×16), `UNLICENSE`.
- `vello/vello_common/src/tile.rs:45-151, 263-266`; `strip.rs:17-30, 312-495, 584-595`;
  `vello_gpu/src/lib.rs:53-75`; `vello_gpu_shaders/shaders/render.wesl:157-401`; `ARCHITECTURE.md`.
- `vello/glifo/src/atlas/cache.rs:69`.
- `zed/crates/gpui/src/path_winding.rs:1-26, 34, 101-150, 309`; `zed/crates/gpui/src/scene.rs:1060-1145`;
  `zed/crates/gpui_wgpu/src/shaders.wgsl:1134-1310`.
- `makepad/libs/font_core/src/slug.rs:1-45`; `makepad/draw/src/text/fonts.rs:69, 119, 225`;
  `makepad/draw/src/shader/draw_text.rs:107-145, 472-490`;
  `makepad/platform/script/resources/glyph_coverage.splash:46-90, 276-300, 342-372, 390-430`;
  `makepad/draw/src/vector/feather.rs`, `bands.rs`, `triangulate.rs`; `makepad/platform/hal/src/font/service.rs:28-30`.
- `slug/README.md`, `slug/SlugPixelShader.hlsl:17-31, 34, 96-135, 139-250`, `slug/SlugVertexShader.hlsl:47-87`.
- `harfbuzz/src/hb-gpu.h:79-160`, `hb-gpu-fragment.wgsl`, `hb-gpu-cu2qu.hh`, `hb-gpu-paint.cc`.
- `skia/src/gpu/graphite/Device.cpp:465-490, 2152-2310`; `skia/src/gpu/graphite/render/` (các RenderStep:
  `TessellateWedges`, `TessellateCurves`, `TessellateStrokes`, `MiddleOutFan`, `CoverBounds`, `CoverageMask`,
  `AnalyticRRect`, `PerEdgeAAQuad`, `CircularArc`, `WideTile`).
- `pathfinder/renderer/src/tiles.rs:19-20`; `forma/forma/src/gpu/rasterizer/rasterizer.wgsl`, `forma/forma/src/segment.rs`.
- Repo này: `crates/gui/src/scene.rs`, `shape.rs`, `gpu/raster.rs`, `gpu/mod.rs:267, 1498-1560`, `icon.rs:177`;
  `docs/research-2026-11-21.md` mục 6.7, 7.3; `docs/adr/0006-*`, `0011-*`.

Tài liệu:
- Lengyel, "GPU-Centered Font Rendering Directly from Glyph Outlines", JCGT 2017: https://jcgt.org/published/0006/02/02/
- Terathon, "A Decade of Slug": https://terathon.com/blog/decade-slug.html
- Levien & Uguray, "GPU-friendly Stroke Expansion" (2024): https://arxiv.org/abs/2405.00127
- Ohlarik, "Precisions, Precisions": https://help.agi.com/AGIComponents/html/BlogPrecisionsPrecisions.htm ; Cesium
  `czm_translateRelativeToEye`: https://cesium.com/downloads/cesiumjs/releases/b24/Documentation/czm_translateRelativeToEye.html
- Loop–Blinn: https://www.microsoft.com/en-us/research/wp-content/uploads/2005/01/p1000-loop.pdf ; GPU Gems 3 ch. 25:
  https://developer.nvidia.com/gpugems/gpugems3/part-iv-image-effects/chapter-25-rendering-vector-art-gpu
- Slug tham chiếu: https://github.com/EricLengyel/Slug
- Chromium: `cc/layers/tile_size_calculator.cc`, `cc/layers/picture_layer_impl.cc`, `cc/trees/layer_tree_settings.h`,
  `cc/base/features.h`, `third_party/blink/renderer/platform/widget/compositing/layer_tree_settings.cc` tại
  https://chromium.googlesource.com/chromium/src/+/refs/heads/main/ ; xoá low-res:
  https://chromium.googlesource.com/chromium/src/+/868290b442ae97fa52aec8dd56da8b333baa9b89
- Figma: https://www.figma.com/blog/building-a-professional-design-tool-on-the-web/ ,
  https://www.figma.com/blog/figma-rendering-powered-by-webgpu/
- tldraw culling: https://tldraw.dev/sdk-features/culling ; Vello `AaConfig`: https://docs.rs/vello/latest/vello/enum.AaConfig.html
- Box2D dynamic tree: https://box2d.org/files/ErinCatto_DynamicBVH_Full.pdf
- Chromium RenderingNG: https://developer.chrome.com/docs/chromium/renderingng-architecture
