# GPU data chunk: biểu đồ hàng triệu điểm trên GPU

Ngày: 2026-11-21. Phạm vi: thiết kế một loại chunk trong scene của `gui`. Chunk này giữ buffer dữ liệu trên GPU, chạy
compute pass (biến đổi, cull, giảm mẫu) rồi vẽ, và vẫn hợp với phần còn lại của UI: thứ tự vẽ, clip bo góc,
transform theo property tree, damage. Người dùng đầu tiên là biểu đồ: line, area, scatter, bar, heatmap,
candlestick, chuỗi thời gian streaming, pan/zoom ở 120 Hz.

Đường dẫn trong ghi chú này là tương đối so với gốc repo. Mã tham chiếu nằm trong `references/`.

## 1. Kết luận

- **Đơn vị là một chunk dữ liệu, không phải "GPU-driven mọi thứ".**
  - UI thường vẫn dùng uber-pipeline quad SDF (mục 6 của `docs/research-2026-11-21.md`).
  - Chỉ chunk dữ liệu mới có buffer riêng, compute pass riêng và draw riêng.
  - Trong pass chính, mỗi chunk vẫn chiếm đúng một chỗ trong thứ tự vẽ.
- **Giảm mẫu theo cột pixel kiểu M4, chạy trên một kim tự tháp min/max giữ sẵn trên GPU.**
  - Với chuỗi có x tăng dần, mỗi cột pixel vật lý giữ bốn giá trị: điểm đầu, điểm cuối, min, max. Bài M4 chứng
    minh như vậy là đủ để vẽ line không sai pixel nào.
  - Kim tự tháp (cây đoạn, mỗi nút 64 con) cho phép tính M4 của một cột trong O(64·log₆₄ n) thay vì O(điểm trong
    cột). Nhờ đó chi phí mỗi frame gần như không phụ thuộc số điểm: pan/zoom 120 Hz trên 100 triệu điểm vẫn rẻ.
  - Kết quả vẫn chính xác, không phải xấp xỉ như LTTB.
- **Line và area vẽ vào một lớp coverage của chunk, theo phép hợp (blend `Max`), rồi composite một lần.**
  - Cách này cho kết quả giống một path SVG/Canvas tô một lần như Chrome vẽ: không đậm lên ở chỗ nối, không đậm lên ở
    chỗ các segment chồng nhau, và AA phân tích không cần MSAA.
  - Bar, candlestick, heatmap và scatter đục vẽ thẳng trong pass chính, clip trong shader.
- **x lưu trên GPU dạng i64 (hai `u32`).** Shader trừ gốc của view theo số nguyên có nhớ rồi mới đổi sang f32. Nhờ đó độ
  chính xác luôn tương đối với khoảng đang nhìn, kể cả với timestamp nano giây. y lưu f32, tương đối với gốc của
  series.
- **Indirect draw chỉ dùng khi GPU quyết định số lượng.**
  - Trường hợp đó gồm: scatter đã nén theo viewport, chunk tuỳ biến của người dùng.
  - Line, area, bar và candle có số instance CPU đã biết (2·W hoặc số điểm trong khoảng nhìn thấy), nên vẽ trực
    tiếp.
  - Lý do: wgpu bật kiểm tra indirect mặc định, kể cả release, và mỗi lô indirect tốn thêm một compute pass (mục 3.2).
    Mình giữ kiểm tra đó vì an toàn, nên chỉ dùng indirect khi nó thật sự có ích.
- **Hover và picking làm trên CPU, đồng bộ.**
  - Dữ liệu gốc ở CPU (bản `Arc` bất biến) cũng là nguồn cho tooltip và AccessKit.
  - Chuỗi có x tăng: tìm nhị phân theo x, rồi quét cột bằng kim tự tháp CPU.
  - Scatter: lưới không gian trên CPU.
  - Không đọc ngược id-buffer từ GPU cho biểu đồ, vì sẽ trễ 1–2 frame. Readback bất đồng bộ chỉ dành cho chunk tuỳ biến.
- **Cần đổi kế hoạch hiện tại ở bốn chỗ (mục 6):**
  - bỏ backend GL;
  - xin limit thật của adapter thay vì `downlevel_defaults`;
  - mở lại một phần quyết định "bỏ GPU preprocessing" ở mục 6.3, có giới hạn;
  - thay `crates/shadcn/src/chart.rs` (đang dựng `Shape` raster bằng tiny-skia) bằng chunk.

## 2. Hiện trạng liên quan

- **Scene là một `Vec<Item>` phẳng theo thứ tự vẽ** (`crates/gui/src/scene.rs`).
  - Mỗi item mang `Clip` (rect + bán kính).
  - Chưa có property tree; đó là kế hoạch ở mục 6.7 của tài liệu nghiên cứu.
- **Renderer** (`crates/gui/src/gpu/mod.rs`):
  - Một render pipeline. Mỗi prim là 16 `vec4` trong storage buffer.
  - Mỗi pass vẽ `draw(0..4, instances)` theo đoạn (`gpu/mod.rs:596-609`).
  - Không có compute pass, không có indirect.
- **Device xin `wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits())`** (`gpu/mod.rs:265-268`).
  - `using_resolution` chỉ chép giới hạn kích thước texture (`references/wgpu/wgpu-types/src/limits.rs:807-814`).
  - Vì vậy hiện tại bị kẹp ở 128 MiB mỗi binding storage, 256 MiB mỗi buffer, và 4 storage buffer mỗi stage
    (`limits.rs:466-492`, `:597-614`), dù GPU desktop cho nhiều hơn hẳn.
- **`Cargo.toml` của gui ghi "Vulkan or GL on Linux"** (`crates/gui/Cargo.toml:28`). CI chạy lavapipe, tức Vulkan
  phần mềm (ADR-0011).
- **Biểu đồ shadcn hiện tại** (`crates/shadcn/src/chart.rs`):
  - Dựng `Shape` cho area, bar, line, pie; tiny-skia raster chúng một lần cho mỗi shape và mỗi offset sub-pixel.
  - Phù hợp với vài chục điểm. Không dùng được cho dữ liệu lớn hay streaming.
  - ADR-0011 ghi trang `chart` là một trong những trang chậm nhất (p95 30,5 → 6,7 ms).

## 3. Nghiên cứu

### 3.1 rerun `re_renderer`

Nguồn: `references/rerun/crates/ui_tools/re_renderer` (gọi tắt `RR`), HEAD 5a8759e.

- **Lưu dữ liệu trong texture, không trong buffer, vì WebGL.**
  - Chính tác giả ghi: ở mức WebGPU đầy đủ thì buffer thô "dễ dùng hơn và hợp hơn" (`RR/src/renderer/lines.rs:22-23`).
  - Line: vị trí `Rgba32Float` 16 byte/đỉnh (vec3 + strip index bitcast), strip `Rg32Uint` 8 byte/strip (màu srgba8,
    cờ, bán kính f16), id picking 8 byte/strip (`lines.rs:108-139`, `:418-429`).
  - Point: `Rgba32Float` vị trí + bán kính, màu `Rgba8UnormSrgb`, id picking `Rg32Uint`
    (`RR/src/renderer/point_cloud.rs:1-13`, `:380-391`).
- **Một draw cho mỗi batch, không instancing, không vertex buffer.**
  - Mỗi đỉnh khung sinh 6 đỉnh; vertex shader đọc 4 vị trí (trước, đầu, cuối, sau) qua `vertex_index`
    (`lines.rs:7-20`, `:615-618`, `:844`; `RR/shader/lines.wgsl:134-332`).
  - Đầu strip mới thì quad bị thu về một điểm (`lines.wgsl:175`, `:210-212`).
- **Nối và đầu mút.**
  - Nối là các quad rời chồng nhau; hình nối được cắt trong fragment shader (`lines.rs:43-55`;
    `lines.wgsl:311-318`).
  - Đầu mút có ba kiểu: tam giác, tròn, kéo dài (`lines.rs:233-274`).
- **Độ rộng.** Dấu của `Size` chọn đơn vị: dương là đơn vị scene, âm là điểm UI (`RR/src/size.rs:7`, `:28`;
  `RR/shader/utils/size.wgsl:14-22`).
- **AA:**
  - Coverage tính từ khoảng cách tới khung segment, mép mờ 1 pixel; quad nới thêm nửa pixel để line mảnh không bị đứt
    quãng (`lines.wgsl:285-298`, `:346-363`).
  - Mặc định dùng alpha-to-coverage trên MSAA 4x (`lines.wgsl:388-391`; `RR/src/context.rs:47-48`).
  - Có pipeline premultiplied alpha riêng cho phase trong suốt (`lines.rs:739-757`).
- **Dựng lại và upload lại mọi thứ mỗi frame.** "Expected to be recreated every frame" (`lines.rs:194`).
  - Staging belt: các khúc 32 MiB map sẵn, vòng active/closed/free, co lại về 1,5× đỉnh có suy giảm 0,95 mỗi frame
    (`RR/src/allocator/cpu_write_gpu_read_belt.rs:454-519`, `:645-715`; `context.rs:140-144`).
  - Dữ liệu vượt dung lượng texture thì bị bỏ, kèm cảnh báo (`RR/src/line_drawable_builder.rs:147-199`;
    `RR/src/allocator/data_texture_source.rs:8-18`).
- **Không có compute, indirect hay storage buffer.**
  - Grep `dispatch_workgroups`, `draw_indirect`, `ComputePipeline`, `var<storage>` không ra kết quả nào trong `src`
    hay `shader`.
  - Tier đầy đủ không đòi feature nào và dùng limit WebGL2 (`RR/src/device_caps.rs:71-109`, `:284-292`).
- **Không có LOD hay giảm mẫu trong `re_renderer`.** Cách scale của nó là: upload tối thiểu 16 byte/điểm, một draw mỗi
  batch, trần là kích thước texture.
- **Phase vẽ.**
  - Thứ tự: Opaque, Background, Transparent, Volume, PickingLayer, OutlineMask, Compositing
    (`RR/src/draw_phases/mod.rs:31-80`; `RR/src/view_builder.rs:751-1015`).
  - Renderer báo phase qua `EnumSet<DrawPhase>`. Bind group 0 là global của view, 1–3 thuộc renderer
    (`RR/src/renderer/mod.rs:64-190`). Mình lấy quy ước này cho chunk tuỳ biến (mục 4.9).
- **Picking.**
  - Target `Rgba32Uint`: object id u64 và instance id u64. Chỉ vẽ một rect nhỏ quanh con trỏ bằng projection đã cắt,
    trong một pass riêng (`RR/src/draw_phases/picking_layer.rs:4-10`, `:89-113`, `:240-253`).
  - Đọc ngược qua belt (`RR/src/allocator/gpu_readback_belt.rs:330-450`), lấy kết quả mới nhất, nên trễ ít nhất một
    frame.
- **Biểu đồ chuỗi thời gian của rerun không dùng `re_renderer`.**
  - `Cargo.toml` gốc khai báo `re_view_time_series` (`references/rerun/Cargo.toml:94`) và `egui_plot = "0.38.0"`
    (`:258`). Nghĩa là biểu đồ vẽ trên CPU qua egui.
  - Bản checkout thưa không có crate đó. Việc nó gộp theo pixel (Average/MinMax) là **chưa kiểm chứng**.
- **Bài học cho mình.** `re_renderer` tối ưu cho đám mây điểm 3D, không cho chuỗi 1 chiều đã sắp xếp. Mình lấy:
  - quy ước bind group;
  - độ rộng theo đơn vị UI;
  - AA bằng khoảng cách với quad nới nửa pixel;
  - belt có suy giảm;
  - readback tagged theo frame.

  Mình bỏ:
  - data texture (mình không nhắm WebGL);
  - upload lại mỗi frame;
  - MSAA.

### 3.2 wgpu: compute, indirect, limit, readback

Nguồn: `references/wgpu` (30.0.0; bản phát hành mới nhất là 30.0.2, `CHANGELOG.md:450`).

| Khả năng | Vulkan | Metal | DX12 | GL/GLES |
| --- | --- | --- | --- | --- |
| Compute + `draw_indirect` (`DownlevelFlags::INDIRECT_EXECUTION`, `wgpu-types/src/limits.rs:1170`) | Luôn có (`wgpu-hal/src/vulkan/adapter.rs:806`) | Có, trừ Apple1/2 (`metal/adapter.rs:1564`) | Có | Cần GLES 3.1 / GL 4.3 (`gles/adapter.rs:381-399`) |
| `multi_draw_indirect` | Gốc nếu có `multiDrawIndirect`, không thì lặp (`vulkan/command.rs:1196-1224`) | Lặp từng draw; từ 512 draw trở lên dùng ICB (`metal/command.rs:1636-1645`, `metal/icb.rs:34`) | `ExecuteIndirect` (`dx12/command.rs:1542-1580`) | Lặp (`gles/command.rs:1140`) |
| `MULTI_DRAW_INDIRECT_COUNT` (`features.rs:590`) | Vulkan 1.2 / `VK_KHR_draw_indirect_count` | **Không** (stub trống, `metal/command.rs:1723`) | Có, nhưng Bevy tắt vì lỗi wgpu #7974 (`references/bevy/crates/bevy_render/src/render_phase/mod.rs:1202-1206`) | Không |
| `INDIRECT_FIRST_INSTANCE` (`features.rs:1416`) | Gần như luôn | Apple3+/Mac1+ | Luôn | Chỉ GL 4.2+ |
| `SUBGROUP` (`features.rs:895`) | Có | Có (SIMD-group) | SM 6.0 + WaveOps | Không |
| `SHADER_F64` (`features.rs:812`) | Có | **Không** | **Không** | Không |
| `SHADER_FLOAT32_ATOMIC` (`features.rs:305`) | Có (ext) | MSL 3.0, Apple7+ | **Không** | Không |
| `atomic<u32>` trong storage/workgroup | Lõi WGSL | Lõi | Lõi | Lõi (nếu có compute) |

Hệ quả cho thiết kế:

- **Không dựa vào biến thể `_count`.** Metal không có, DX12 thì bị lỗi. Một chunk = một hoặc vài draw, nên không cần
  multi-draw.
- **Không dựa vào f64 hay float atomics trong shader.**
  - x dùng i64 giả lập bằng `vec2<u32>`.
  - Min/max dùng reduction trong workgroup (xác định, không cần atomic).
  - Đếm mật độ dùng `atomicAdd` trên u32 (giao hoán, nên vẫn xác định).
- **Kiểm tra indirect** (`references/wgpu/wgpu-types/src/instance.rs:202-225`):
  - Bật mặc định cả ở release (`:280-286`). Nó biến lệnh indirect sai thành no-op.
  - Cái giá: một compute dispatch và một bản sao args cho mỗi lô.
  - Tắt nó thì args sai là undefined behaviour. Trên DX12, tắt nó còn làm hỏng `vertex_index`/`instance_index`
    (`instance.rs:217-222`).
  - **Giữ bật** theo tinh thần "Safety holds" của `AGENTS.md`. Vì vậy chỉ dùng indirect khi GPU quyết định số lượng.
- **Limit.**
  - Mặc định WebGPU: 128 MiB mỗi binding storage, 256 MiB mỗi buffer, 8 storage buffer mỗi stage, workgroup memory
    16384, 256 invocation (`limits.rs:466-492`).
  - `downlevel_defaults` hạ xuống 4 storage buffer mỗi stage và workgroup 16352 (`:597-614`).
  - Khi kiểm tra indirect bật, kích thước buffer bị kẹp dưới 4 GiB (`wgpu-core/src/instance.rs:612-625`).
  - **Quyết định:** xin `adapter.limits()` cho `max_buffer_size`, `max_storage_buffer_binding_size` và
    `max_storage_buffers_per_shader_stage`. Dù vậy vẫn chia dữ liệu thành trang ≤ 128 MiB, để chạy được trên mọi
    adapter và để upload theo trang.
- **Readback.**
  - API: `Buffer::map_async` (`wgpu/src/api/buffer.rs:402`), `map_buffer_on_submit` mới trên encoder
    (`wgpu/src/api/command_buffer_actions.rs:103`), `Device::poll(PollType::Poll)` (`wgpu/src/api/device.rs:110`).
  - Upload: `Queue::write_buffer_with` (`wgpu/src/api/queue.rs:218`) ghi thẳng vào vùng staging, không qua `Vec`
    trung gian. Có thêm `util::StagingBelt` (`wgpu/src/util/belt.rs:72-325`).
- **Đo thời gian.**
  - `TIMESTAMP_QUERY` có trên Vulkan, DX12 và GL có ext.
  - Trên Metal, `INSIDE_PASSES` thường thiếu, nên dùng `timestamp_writes` của pass (`metal/adapter.rs:1407-1420`).
  - Devtools (ADR-0010) cần số đo compute theo chunk.

### 3.3 Bevy `gpu_preprocessing` và gizmo line

Nguồn: `references/bevy` (HEAD 8c3f961). Shader là `.wesl`.

- **Luồng dữ liệu.**
  - `MeshInput` nằm lâu dài trong `AtomicSparseBufferVec` có free list
    (`crates/bevy_render/src/batching/gpu_preprocessing.rs:315-327`).
  - Mỗi instance mỗi view có một `PreprocessWorkItem` (`:786-799`).
  - Compute 64 luồng cull frustum OBB với 5 mặt phẳng (`crates/bevy_pbr/src/render/mesh_preprocess.wesl:132-160`), rồi
    `atomicAdd` để lấy chỗ ghi (`:372-376`).
  - `build_indirect_params.wesl` dựng args, mỗi luồng một draw (`:61-131`).
- **Thứ tự bị mất.** Lấy chỗ bằng atomic nên thứ tự instance trong một draw không xác định. Với mesh đục thì không sao.
  **Với dấu biểu đồ trong suốt chồng nhau thì sai**, và phá yêu cầu "incremental bằng cold rebuild" của mình. Mình nén
  bằng prefix sum ổn định thay vì atomic append.
- **Kiểm tra năng lực:** None / PreprocessingOnly / Culling theo feature và limit, kèm blocklist driver
  (`gpu_preprocessing.rs:1545-1603`). Mình chỉ cần một mức: đòi compute + indirect khi khởi động, thiếu thì báo lỗi
  như ADR-0011 làm khi không có adapter.
- **Upload thưa.** Có bitset bẩn; quá 15% bẩn thì ghi cả, không thì scatter bằng compute
  (`crates/bevy_render/src/render_resource/sparse_buffer_vec.rs:97-103`, `:391-466`;
  `sparse_buffer_update.wesl:1-27`). Với chuỗi streaming thì phần bẩn luôn là một đoạn đuôi liên tục, nên chỉ cần
  `write_buffer` cho đoạn đó.
- **Prefix sum trên GPU.** `allocate_uniforms.wesl:1-26`: scan Hillis-Steele trong workgroup 256, rồi scan toàn cục,
  rồi phát ra. Đây là mẫu cho bước nén scatter của mình.
- **Gizmo line** (`crates/bevy_gizmos_render`):
  - Mỗi segment một instance, 6 đỉnh; strip bind cùng buffer ở hai offset (`lib.rs:410-432`). Độ rộng tính theo pixel
    màn hình (`lines.wesl:62-67`, `:114-131`).
  - **Không có AA trong fragment** (`lines.wesl:180-183`), dựa vào MSAA. Dash có mép cứng (`:164-198`). Nối là tam
    giác chồng lên segment, nên line trong suốt bị đậm ở chỗ nối (`line_joints.wesl`).
  - Không dùng được cho chất lượng biểu đồ. Chỉ lấy ý "bind cùng buffer ở hai offset".
- **Đánh giá chung.** Khoảng 3.200 dòng Rust và 6 compute pass mỗi view là để phục vụ hàng vạn mesh 3D có occlusion.
  Biểu đồ 2D chỉ cần: một pass giảm mẫu theo cột, một pass nén có thứ tự cho scatter, và draw trực tiếp hoặc một
  `draw_indirect`. Nhận xét ở mục 6.3 của tài liệu nghiên cứu ("UI chỉ 10³–10⁴ instance") vẫn đúng cho UI. Chunk dữ
  liệu là ngoại lệ có giới hạn rõ (mục 6).

### 3.4 Giảm mẫu và LOD

- **M4** (Jugel và cộng sự, PVLDB 7(10), 2014, <https://www.vldb.org/pvldb/vol7/p797-jugel.pdf>):
  - Mỗi khoảng thời gian ứng với một cột pixel giữ 4 bộ: min, max, đầu, cuối. Định lý 2: tồn tại tập con ≤ 4·w điểm
    vẽ ra line hai màu không sai pixel nào.
  - Chỉ dùng MinMax là sai: thiếu điểm đầu và cuối thì nối giữa các cột bị sai. Trên ảnh thử 100×20, MinMax sai 30
    pixel, RDP sai 39, M4 sai 0.
  - Điều kiện:
    - w phải là độ phân giải thật (pixel vật lý);
    - nhóm phải trùng cột pixel, hoặc là bội nguyên của nó;
    - client không được co giãn thêm.
  - Chứng minh chỉ cho raster nhị phân. Với AA thì bài chỉ có thực nghiệm (DSSIM còn tốt hơn).
- **MinMaxLTTB** (Van Der Donckt và cộng sự, IEEE VIS 2023, <https://arxiv.org/abs/2305.00332>): chọn trước min/max,
  rồi chạy LTTB. Nhanh hơn LTTB hơn một bậc.
- **tsdownsample** (<https://github.com/predict-idlab/tsdownsample>, Rust + SIMD): `downsample_rs/src/m4.rs` giữ
  đầu, cuối, argmin, argmax mỗi bin. Bin chia đều theo x, không gắn với cột pixel. Muốn có bảo đảm của M4 thì người
  gọi phải đặt `n_out = 4·số pixel`.
- **LTTB** (Steinarsson 2013, <http://hdl.handle.net/1946/15343>; trang luận văn trả 403 nên **chưa kiểm chứng** với
  bản gốc): mỗi bucket giữ một điểm. Nó giữ hình dạng, không giữ cực trị, và có phụ thuộc tuần tự giữa các bucket. Vì
  vậy không chính xác theo pixel và khó song song trên GPU. **Bỏ.**
- **Các thư viện:**
  - **uPlot** (<https://github.com/leeoniya/uPlot/blob/master/src/paths/linear.js>, L53-54): bật giảm mẫu khi số điểm
    ≥ 4× số pixel. Mỗi cột giữ in/min/max/out và vẽ theo thứ tự in → min → max → out. Đây chính là M4 trong path
    builder Canvas2D. Con trỏ dùng tìm nhị phân trên x (`src/utils.js` L1-21, `closestIdx`).
  - **SciChart.js** (<https://www.scichart.com/documentation/js/current/typedoc/enums/eresamplingmode.html>): các chế
    độ Auto, MinMax, Min, Max, Mid, MinMaxWithUnevenSpacing. Scatter và x không sắp xếp thì không resample (theo diễn
    đàn, **chưa kiểm chứng** trong mã).
  - **LightningChart JS:** tự nhận "tới 4 tỷ mẫu" và 400 kênh × 1 kHz streaming. Thuật toán bên trong không công bố.
  - **deck.gl PathLayer:** mỗi segment một instance, với `instanceLeft/Start/End/RightPositions` và `*64Low` (hi/lo), cùng
    `jointRounded`, `capRounded`, `miterLimit`
    (<https://github.com/visgl/deck.gl/blob/master/modules/layers/src/path-layer/path-layer.ts> L281-302).
  - **Plotly scattergl:** regl-line2d cho line (nối bevel/round, dash, giả lập Float64); regl-scatter2d với
    point-cluster (quadtree, `range(box, {lod})`) để giảm điểm scatter (<https://github.com/gl-vis/regl-scatter2d>,
    <https://github.com/dy/point-cluster>).
  - **Datashader** (<https://datashader.org/getting_started/Pipeline.html>): chiếu lên lưới pixel, gộp một lượt (đếm,
    tổng, min, max), rồi tô màu. Đây là mẫu cho scatter dày đặc và heatmap của mình.
  - **matplotlib:** gộp segment khi khoảng cách vuông góc trong toạ độ màn hình < 1/9 px
    (<https://matplotlib.org/stable/users/explain/artists/performance.html>).
- **Phần mới của mình là kim tự tháp min/max.**
  - uPlot và tsdownsample quét O(n) điểm nhìn thấy mỗi lần vẽ.
  - Một cây đoạn lưu (min, max) theo bucket 64^k trả lời min/max của một khoảng bất kỳ trong O(64·log₆₄ n). Điểm
    đầu và cuối cột chỉ cần tìm nhị phân trên x.
  - Kết quả vẫn đúng M4, vì min/max của hợp các bucket bằng min/max của các điểm.

### 3.5 Chất lượng nét vẽ

- **Khoảng cách tới segment** (Inigo Quilez, <https://iquilezles.org/articles/distfunctions2d>):
  `h = clamp(dot(pa,ba)/dot(ba,ba),0,1); d = length(pa - ba*h)`.
  - `d − w/2` cho hình capsule: đầu tròn, nối tròn tự nhiên.
  - Coverage = `clamp(0.5 − (d − w/2), 0, 1)` theo pixel vật lý. Đây là mép mờ 1 pixel, cùng kiểu AA mà uber-shader
    đang dùng cho rect.
- **Nối miter/bevel và đầu mút vuông:**
  - Cần biết đỉnh trước và sau, như deck.gl và rerun đọc 4 điểm.
  - Fragment kiểm thêm nửa mặt phẳng tại mỗi đầu. Miter dùng giới hạn (mặc định 4 như deck.gl và SVG), quá thì về
    bevel.
  - Mục tiêu là giống SVG mà unovis/shadcn-vue phát ra (`stroke-linejoin`, `stroke-linecap` của series).
- **Đậm lên ở chỗ chồng khi line trong suốt hoặc có mép AA:** đây là vấn đề đã biết
  (<https://webglfundamentals.org/webgl/lessons/webgl-qna-don-t-blend-a-polygon-that-crosses-itself.html>,
  <https://mattdesl.svbtle.com/drawing-lines-is-hard>). Ba cách giải:
  1. Stencil "mỗi pixel một lần": bỏ mất AA ở chỗ chồng.
  2. Hình nối không chồng nhau: phức tạp, mà vẫn sai khi line tự cắt.
  3. **Vẽ coverage của series vào target riêng với `BlendOperation::Max`, rồi composite một lần với màu × alpha.**
     Phép hợp không bao giờ cộng dồn và giữ được AA. Chrome tô một path stroke như một vùng duy nhất, nên cách 3 cho
     kết quả gần Chrome nhất. **Chọn cách 3.**
- **Dash:**
  - Cần độ dài cung tích luỹ ở mỗi đỉnh (prefix sum), như `a_linesofar` của Mapbox
    (<https://cdn.jsdelivr.net/npm/maplibre-gl@5.24.0/src/shaders/glsl/line_sdf.vertex.glsl>).
  - regl-line2d tính dash trong không gian màn hình bằng `fract(dot(tangent, gl_FragCoord))`, nên không liền qua chỗ
    nối. **Bỏ.**
  - Ở chế độ M4, độ dài cung tính trên các segment đã giảm mẫu, theo pixel. Đây là đúng thứ được vẽ, nên dash vẫn
    đều.
- **Area:**
  - Mỗi segment một hình thang từ baseline tới line. Cạnh đứng do phần cứng raster; quy tắc top-left bảo đảm mỗi pixel
    được tính đúng một lần, nên không có đường nối.
  - Chỉ cạnh trên cần AA theo khoảng cách. Phép hợp `Max` lo phần chồng.
  - Ở chế độ M4, mỗi cột là một quad đứng từ baseline tới max (hoặc min nếu dưới baseline). Đúng tới mức cột, vì phần
    tô của một cột là hợp các [baseline, yᵢ].

### 3.6 Độ chính xác của x lớn

- **Các cách đã có:**
  - deck.gl fp64: hai f32, khoảng 46 bit mantissa, chậm khoảng 10 lần. Nay deck.gl dùng gốc động theo viewport
    (<https://github.com/visgl/deck.gl/blob/master/docs/developer-guide/fp64.md>).
  - Cesium GPU RTE: `positionHigh`/`positionLow`
    (<https://cesium.com/downloads/cesiumjs/releases/b28/Documentation/czm_translateRelativeToEye.html>).
  - regl-line2d tách phần nguyên và phần lẻ rồi khai triển tích (`index.js` L30-35).
- **Gốc theo khối với offset f32 là chưa đủ.** Ví dụ: một khối 65.536 điểm trải một năm tính bằng ns (≈3·10¹⁶) chỉ
  chính xác tới khoảng 2 giây. Zoom tới 1 ms/pixel trong khối đó sẽ sai.
- **Chọn: x là i64 tick trên GPU (`vec2<u32>` lo/hi).**
  - Mỗi frame CPU gửi `view_x0` dạng i64 và `px_per_tick` dạng f64 → f32.
  - Shader tính `x − view_x0` bằng phép trừ có mượn, ra số có dấu nhỏ, rồi đổi sang f32 và nhân với tỉ lệ.
  - Sai số khi đó luôn là 2⁻²⁴ của khoảng đang nhìn, tức nhỏ hơn 1 pixel ở mọi mức zoom. Giá: 4 phép toán số nguyên và
    8 byte cho mỗi x.
  - f64 (thời gian dạng giây) đổi sang i64 tick ở biên API, với đơn vị tick do series chọn (ns, µs, hay "chỉ số").
- **y lưu f32 tương đối với `y_origin` của series** (f64 ở CPU, ví dụ giá trị đầu tiên). Với giá 100.000,00 mà bước
  0,01, f32 tuyệt đối thiếu một chữ số, còn tương đối thì đủ. Nếu một series cần hơn 24 bit trong khoảng nhìn thấy, nó
  chọn `YPrecision::Split` (hi/lo f32, như Cesium), tốn gấp đôi băng thông.

### 3.7 Hover và picking

- **Id-buffer trên GPU** (rerun): đúng tới từng pixel, nhưng trễ ít nhất một frame vì `map_async`, cần thêm một pass,
  và kết quả đến bất đồng bộ.
- **Chỉ mục trên CPU:**
  - uPlot tìm nhị phân trên x trong khoảng nhìn thấy, O(log n), đồng bộ.
  - point-cluster dùng quadtree cho scatter.
  - Không tìm được nguồn gốc so sánh hai cách. Lập luận của mình:
    - hover của chuỗi thời gian cần "điểm gần x nhất", mà tìm nhị phân trả lời ngay;
    - tooltip, AccessKit và scenario headless cần kết quả đồng bộ và xác định.
- **Chọn CPU.**
  - Chuỗi có x tăng: tìm nhị phân theo x tới cột dưới con trỏ, rồi lấy điểm gần nhất theo khoảng cách màn hình trong
    cột ±1. Kim tự tháp CPU giúp bỏ qua bucket không thể gần hơn.
  - Scatter: lưới đều theo ô (cập nhật khi append), truy vấn ô quanh con trỏ.
  - Chunk tuỳ biến có thể xin readback (mục 4.9).

## 4. Thiết kế đích

### 4.1 Hình dạng tổng thể

```text
UI thread (reactive)                                   GPU (một frame)
------------------------------------------------       --------------------------------------------
Series<X,Y> (Arc<[...]> theo trang, kim tự tháp CPU)   1. upload: các khoảng dữ liệu mới (write_buffer_with)
   │ append / replace / clear (lệnh có version)        2. pyramid: cập nhật bucket ở đuôi (compute)
   ▼                                                    3. per chunk bẩn:
DataChunk node  ──  view (x0,x1,y0,y1) đọc trong            a. bounds: biên cột (compute, O(W log n))
   │               phase "chunk"                            b. m4 / bins / compact (compute)
   ▼                                                        c. coverage: draw vào lớp coverage (Max)
Scene::Item::Chunk { id, bounds, clip, transform,       4. pass chính: prim KIND_CHUNK đọc lớp coverage
                     params POD, version }                 (hoặc draw trực tiếp) đúng thứ tự vẽ
```

- **Scene vẫn là dữ liệu bất biến.**
  - `Item::Chunk` chỉ mang id, version và tham số POD (view, màu, độ rộng, đã đổi sang tick và pixel).
  - Dữ liệu thật nằm trong `ChunkStore` của renderer, giống atlas.
  - Lệnh dữ liệu (`DataOp`) đi cùng commit và tham chiếu trang `Arc` bất biến, nên một render thread về sau có thể nhận
    chúng mà không sao chép (mục 6.7.14 của tài liệu nghiên cứu).
- **Mỗi chunk chiếm một chỗ trong thứ tự vẽ của pass chính,** dưới dạng một prim của uber-pipeline. Vì vậy clip bo góc,
  transform và damage đi qua đúng đường của mọi prim khác.

### 4.2 Dữ liệu và buffer

```rust
/// Tick nguyên của trục x: ns, µs, ngày, hoặc chỉ số. Đơn vị do series chọn.
pub struct Tick(pub i64);

/// Một series ở CPU: các trang bất biến, chia sẻ được, kèm kim tự tháp.
pub struct Series {
    id: SeriesId,                       // generational, thuộc Scope (Copy handle)
    order: XOrder,                      // Sorted (bắt buộc cho line/area/bar/candle) | Unsorted (scatter)
    y_origin: f64,
    pages: Vec<Arc<Page>>,              // PAGE = 2^20 điểm
    pyramid: Pyramid,                   // min/max theo bucket 64^k, CPU (picking, cull)
    window: Option<usize>,              // streaming: giữ tối đa N điểm (ring)
    version: u64,
}

pub struct Page {
    x: Box<[i64]>,
    y: Box<[f32]>,                      // y − y_origin
    extra: Columns,                     // OHLC, size, màu theo điểm, giá trị heatmap...
}
```

**Buffer GPU** (trong `ChunkStore`; mỗi trang tối đa 128 MiB, cấp từ pool theo trang):

| Buffer | Bố cục | Byte/điểm | Ghi chú |
| --- | --- | --- | --- |
| `xs` | `array<vec2<u32>>` | 8 | i64 lo/hi |
| `ys` | `array<f32>` (hoặc `vec2<f32>` khi Split) | 4 | tương đối `y_origin` |
| `pyr` | mỗi bucket `vec2<f32>` (min, max), các mức nối tiếp | ≈ 8/63 | mức 0 = bucket 64 điểm |
| `cols` (đầu ra M4) | mỗi cột `{x_first f32, y_first, y_min, y_max, y_last, x_last f32, count u32, flags}` | 32/cột | W × số series, giữ lại giữa các frame |
| `cov` | texture `R8Unorm`/`Rgba8Unorm` cỡ vùng chunk | – | 4 series mỗi texture RGBA, ghi theo `write_mask` từng kênh |

- **Streaming:** ring trên trang. Chỉ số logic `i` ứng với vật lý `(head + i) mod cap`.
  - Append chỉ ghi đoạn đuôi, rồi cập nhật các bucket kim tự tháp chứa đoạn đó: O(k·(1 + 1/64 + …)).
  - Điểm cũ bị đẩy ra thì bucket đầu được tính lại khi đầy vòng.
- **Bộ nhớ:** khoảng 12,1 byte/điểm trên GPU cộng 12 byte ở CPU. 100 triệu điểm ≈ 1,2 GB mỗi bên. Tài nguyên không
  phải ràng buộc, nhưng trang 128 MiB vẫn bắt buộc vì giới hạn binding.

### 4.3 Compute pass

Mọi pipeline được dựng lúc khởi động (`AGENTS.md`: "every pipeline built up front"). Workgroup 64 luồng, hợp với
wavefront và SIMD-group. Dùng subgroup khi có `SUBGROUP`; không có thì reduction trong workgroup memory (≤ 64 × 8
byte, xa dưới 16352).

1. **`pyramid_update`**
   - Đầu vào: khoảng chỉ số vừa ghi.
   - Mỗi workgroup một bucket mức 0: đọc 64 y, reduce min/max, ghi.
   - Lặp lại cho các mức trên, chỉ trên các bucket bị chạm. Mỗi mức một dispatch nhỏ.
   - NaN (khoảng trống) bị bỏ qua khi tính min/max; bucket toàn NaN thì đánh cờ rỗng.
2. **`column_bounds`**
   - Mỗi luồng một biên cột c ∈ [0, W]: tìm `lower_bound(xs, view_x0 + c·ticks_per_px)` bằng tìm nhị phân trên
     `xs`, giới hạn trong [i0, i1] do CPU đã tìm.
   - O(W log n). Kết quả: `bounds[c]`.
3. **`m4`**
   - Mỗi workgroup một (cột, series). Đầu, cuối = `bounds[c]`, `bounds[c+1]−1`.
   - min/max theo truy vấn cây đoạn: phần lẻ đầu và cuối đọc điểm thô, phần giữa đọc bucket ở mức cao nhất vừa khít.
     Tối đa khoảng 2·63 mục mỗi mức, 64 luồng chia nhau, reduce.
   - Ghi `cols[c]`. Khi ít hơn 4 điểm trong cột, ghi luôn các điểm đó; cột đó vẽ thô.
4. **`bins_2d`** (scatter dày đặc, heatmap)
   - Scatter: mỗi luồng một điểm trong các khối nhìn thấy, `atomicAdd(&grid[px], 1)` (hoặc tổng trọng số dạng u32
     fixed-point).
   - Heatmap: mỗi luồng một pixel đích, reduce các ô nguồn rơi vào nó (mean hoặc max, tuỳ series).
   - Phép cộng u32 giao hoán, nên kết quả xác định.
5. **`compact`** (scatter dạng dấu, khi view cắt mạnh theo y)
   - Bước 1: mỗi workgroup đếm số điểm nằm trong rect nhìn thấy (đã nới theo bán kính dấu).
   - Bước 2: scan các tổng, kiểu `allocate_uniforms.wesl` của Bevy.
   - Bước 3: ghi chỉ số theo thứ tự gốc.
   - Bước 4: một luồng ghi `DrawIndirectArgs { vertex_count: 4, instance_count: total, 0, 0 }`. Không cần
     `first_instance` khác 0, nên không phụ thuộc `INDIRECT_FIRST_INSTANCE`.
6. **`stack`** (area và bar chồng)
   - Các series chồng phải có chung lưới x (cùng `Series` khoá x, nhiều cột y).
   - Luồng theo cột hoặc điểm cộng dồn y qua các series theo thứ tự cấu hình, rồi ghi `y_base` và `y_top`.
   - Ở chế độ M4, chồng được tính trên min/max của tổng. Vì vậy kim tự tháp của series chồng được dựng trên giá trị
     đã cộng dồn, không trên từng series.

**Cách chọn chế độ** (ở CPU, mỗi frame, O(log n)): CPU tìm i0, i1 trong khoảng x nhìn thấy, rồi so `n_vis` với `W`.

| Mark | Điều kiện | Chế độ |
| --- | --- | --- |
| Line, area | `n_vis ≤ 2W` | Thô: mỗi segment thật một instance (cùng số pixel với M4, nhưng giữ đúng hình nối) |
| Line, area | `n_vis > 2W` | M4: đầu ra cố định 2W instance |
| Bar | Vạch ≥ 1 px | Mỗi bar một instance |
| Bar | Vạch < 1 px | Gộp theo cột, max và min |
| Candle | Thân ≥ 3 px | Mỗi nến một instance |
| Candle | Thân < 3 px | Gộp OHLC theo cột: open đầu, close cuối, high max, low min (cùng bốn thống kê như M4) |
| Scatter | Mật độ dưới ngưỡng (`n_vis · πr² < k · diện tích vùng`, k ≈ 4) | Dấu |
| Scatter | Mật độ trên ngưỡng | Lưới mật độ + bảng màu |
| Heatmap | Ô ≥ 1 px | Texture dữ liệu, lấy mẫu nearest |
| Heatmap | Ô < 1 px | `bins_2d` |

Ngưỡng nằm trong ADR và có test chuyển chế độ, không có "nhảy" hình: ở ngưỡng, cả hai chế độ phải cho cùng pixel
trong sai số AA.

### 4.4 Vẽ

- **Line** (pipeline `chunk_line`, vẽ vào lớp coverage, blend `Max` trên kênh của series):
  - Mỗi instance một segment, 4 đỉnh, quad bao capsule nới thêm `w/2 + 1` px.
  - Vertex shader đọc 2 đỉnh từ `cols` (chế độ M4) hoặc từ `xs`/`ys` (chế độ thô), cộng đỉnh trước và sau cho
    miter/bevel. x đi qua phép trừ i64 → f32.
  - Ở chế độ M4, mỗi cột sinh hai instance: một vạch đứng (min → max ở x giữa cột) và một nối từ (x_last, y_last)
    của cột này tới (x_first, y_first) của cột không rỗng kế tiếp. Cột rỗng thì instance co về một điểm.
  - Fragment: capsule SDF, nửa mặt phẳng cho nối và đầu mút, dash theo `arc[]` (prefix sum tính trong pass `m4` hoặc lúc
    upload ở chế độ thô).
  - Độ rộng tính theo pixel logic × scale. Line mảnh dưới 1 px vẽ rộng 1 px và nhân alpha theo tỉ lệ (giống Chrome và
    Bevy, `lines.wesl:108-112`).
- **Area** (`chunk_area`, cùng lớp coverage, kênh riêng):
  - Hình thang theo segment ở chế độ thô; quad cột ở chế độ M4.
  - Gradient tô (shadcn dùng gradient dọc cho area) áp ở bước composite, không ở bước coverage.
- **Composite** (prim `KIND_CHUNK` trong uber-pipeline của pass chính):
  - Một quad bằng vùng chunk.
  - Đọc `cov` (một kênh mỗi series), nhân với màu hoặc gradient của series, rồi chồng các series theo thứ tự cấu hình
    (source-over) ngay trong một fragment.
  - Áp clip bo góc và transform như mọi prim khác.
  - Các series cần đúng một lần đọc texture cho mỗi pixel. Hơn 4 series thì cần nhiều texture, mỗi texture một prim
    liên tiếp.
- **Bar, candle, heatmap, scatter đục:**
  - Pipeline `chunk_rect`, `chunk_candle`, `chunk_heat`, `chunk_mark` vẽ thẳng trong pass chính, ngay tại vị trí của
    chunk trong thứ tự vẽ.
  - Bind group 1 chứa bảng clip và transform. Fragment áp clip bo góc như uber-shader.
  - Scatter có alpha < 1 và màu theo điểm thì giữ thứ tự gốc (bước `compact` ổn định). Cùng màu thì source-over giao
    hoán, nên không cần quan tâm thứ tự.
  - Bar dùng công thức diện tích phủ chính xác cho rect thẳng trục, cùng đường với `KIND_SOLID`.
- **Lưới mật độ và heatmap:** một quad, fragment đọc `grid` (u32 hoặc f32) rồi tra bảng màu. Bảng màu là storage 256
  mục (OKLab nội suy sẵn ở CPU). Chuẩn hoá: tuyến tính, log, hoặc cân bằng histogram (histogram tính trong một compute
  nhỏ trên `grid`).
- **Trục, lưới, nhãn, crosshair, tooltip:** là node UI thường xếp quanh và trên chunk. Không vẽ chữ trong chunk.

### 4.5 Thuật toán mỗi frame và độ phức tạp

Gọi `n` là tổng số điểm của series, `n_vis` là số điểm nhìn thấy, `W` là độ rộng vật lý của vùng vẽ, `S` là số
series, `k` là số điểm mới.

1. **Reactive (UI thread).**
   - Ghi vào `Series` (append) đánh dấu chunk bẩn ở mức `NeedsChunkData`, và chỉ khi khoảng mới giao với view.
   - Ghi vào `view` đánh dấu `NeedsChunkView`.
   - Không mức nào chạm layout hay paint của node khác.
2. **Commit.** Với mỗi chunk bẩn:
   - CPU tìm i0, i1: O(S log n).
   - Chọn chế độ, ghi uniform 64–128 byte.
   - Đẩy `DataOp`.
3. **GPU:**
   - Upload O(k).
   - `pyramid_update` O(k).
   - `column_bounds` O(S·W·log n).
   - `m4` O(S·W·64·log₆₄(n/W)).
   - Coverage raster O(S·W) instance, fill ≈ chiều dài nét × độ rộng.
   - Composite một quad.
4. **Damage** = hợp `bounds` (sau transform) của mọi chunk bẩn, đi chung đường gộp rect của mục 6.7.12 trong tài liệu
   nghiên cứu.
   - Append ngoài view thì không có damage và không submit.
   - Nếu chỉ chunk bẩn, pass chính chỉ vẽ lại rect của chunk (scissor) trên canvas bền vững.

Ước lượng: W = 3.000, S = 8, n = 10⁸. `column_bounds` cần khoảng 24.000 × 27 lần đọc. `m4` cần 24.000 nhóm × khoảng 4
mức × ≤ 126 mục, tức khoảng 12 triệu lần đọc f32, tương đương 48 MB. Trên GPU tích hợp (khoảng 60 GB/s) đó là dưới
1 ms; trên GPU rời là khoảng 0,1 ms. Quét thô 10⁸ điểm (1,2 GB) sẽ mất khoảng 20 ms; đó là lý do cần kim tự tháp.
Đây là ước lượng, cần bench xác nhận (`AGENTS.md`: đo để kiểm, không để chặn).

**Pan bằng property tree?** Chromium dời layer khi scroll. Với M4 thì dời lệch một phần pixel sẽ phá tính chính xác
theo cột. Tính lại mỗi frame lại rẻ (bên trên), nên pan và zoom luôn tính lại, không dùng transform của layer. Transform
từ tổ tiên (ví dụ dialog đang scale-in) vẫn áp lên quad composite. Trong lúc đó M4 không còn khớp pixel; điều này chấp
nhận được và được ghi lại.

### 4.6 Vị trí trong frame graph

```text
begin_frame
  └─ upload (queue.write_buffer_with): prim, property tables, DataOp
  └─ encoder:
       compute pass "chunks": pyramid_update → column_bounds → m4 / bins_2d / compact / stack   (chỉ chunk bẩn)
       render pass "chunk coverage" (mỗi texture cov bẩn: clear rect của chunk, vẽ Max)
       render pass "layers" (group, như hiện nay)
       render pass "main" (canvas bền vững, scissor theo damage):
            ... prim UI ... KIND_CHUNK (composite) ... draw trực tiếp chunk_rect/... ... prim UI ...
       blit canvas → surface
  └─ submit, present
```

- **Một compute pass cho mọi chunk.** wgpu tự đặt barrier giữa các dispatch dùng chung buffer. Chunk không bẩn thì
  không chạy gì: `cols`, `grid` và `cov` được giữ từ frame trước.
- **Lớp coverage là texture riêng của chunk,** cấp từ pool layer (loại bỏ theo tuổi và ngân sách byte, mục 6.7.15). Nó
  không phải group: không có opacity hay filter. Opacity của tổ tiên đi qua effect tree như mọi prim.
- **Chunk nằm trong một group** (opacity, mask, transform): composite của chunk vẽ vào layer của group như mọi prim,
  nên không cần gì đặc biệt.

### 4.7 Mức invalidate mới

Mục 6.7.2 của tài liệu nghiên cứu có ba mức: `NeedsLayout` > `NeedsPaint` > `NeedsProperty`. Thêm một mức nằm giữa
`NeedsPaint` và `NeedsProperty`:

- **`NeedsChunk`:** chạy lại upload, compute và coverage của đúng chunk đó, rồi composite lại.
  - Không ghi lại paint chunk của node nào.
  - Bounds không đổi, nên không chạm layout.
- Signal đọc trong closure `view` hoặc `series` của chunk được gắn với phase này. Kiểu thuộc tính nhận closure của
  `AGENTS.md` ("any style or content setter also takes a closure") áp nguyên cho `view`, màu, độ rộng.

### 4.8 API cho người viết biểu đồ

Trong `gui`, cấp thấp, không có giao diện shadcn:

```rust
// Trong setup của component:
let cpu = series::<Tick, f32>(SeriesOptions { order: XOrder::Sorted, window: Some(2_000_000), unit: TickUnit::Nanos });
let mem = series::<Tick, f32>(SeriesOptions { order: XOrder::Sorted, window: Some(2_000_000), unit: TickUnit::Nanos });
let view = signal(View::follow_last(Duration::from_secs(60)));   // hoặc View::fixed(x0, x1, y0, y1)

// Ở thread khác: mailbox mang lô điểm về UI thread (đã có, crates/gui mailbox).
mailbox.on(move |batch: Batch| { cpu.append(&batch.t, &batch.cpu); mem.append(&batch.t, &batch.mem); });

// Trong render:
plot()
    .view(move || view.get())
    .y_auto(YAuto::VisibleMinMax { pad: 0.05 })      // lấy min/max của khoảng nhìn thấy từ kim tự tháp, O(log n)
    .mark(line(cpu).color(theme.chart_1).width(px(1.5)))
    .mark(area(mem).fill(Gradient::vertical(theme.chart_2, 0.4, 0.0)).stroke(px(1.0)))
    .on_hover(move |hit: Option<Hit>| hover.set(hit))  // Hit { series, index, x: Tick, y: f64, screen }
    .class("h-64 w-full rounded-lg")
```

- **`Series` là handle `Copy` thuộc `Scope`,** như `Signal`. Đọc `series.len()` hay `series.visible_range(view)` cũng
  được theo dõi.
- **`append` nhận slice và kiểm tra x không giảm** khi `Sorted`. Sai thì báo lỗi kèm nơi tạo series, không panic, đúng
  lint của dự án.
- **Mark có sẵn:** `line`, `area`, `stacked_area`, `bar`, `stacked_bar`, `scatter`, `candles(ohlc_series)`,
  `heatmap(grid)`, `rule` (đường ngưỡng).
- **`YAuto::VisibleMinMax`** trả min/max của khoảng nhìn thấy bằng kim tự tháp CPU trong O(log n). Đó là chức năng
  "y tự co giãn khi pan" mà biểu đồ streaming cần.
- **`crates/shadcn/src/chart.rs` viết lại trên `plot()`.** Container, tooltip, legend và cấu hình series vẫn là UI
  thường. Không giữ đường `Shape` cũ.

### 4.9 API cho chunk tuỳ biến

```rust
/// Một loại chunk: pipeline dựng lúc khởi động, dữ liệu sống trong ChunkStore.
pub trait ChunkKind: 'static {
    type Params: Pod + PartialEq;                 // POD đi trong Scene (bytemuck, API an toàn)
    /// Dựng mọi pipeline một lần. Group 0 = globals của gui, 1 = transform/clip của chunk, 2–3 = của kind.
    fn pipelines(ctx: &mut PipelineBuilder) -> Self;
    /// Nhận lệnh dữ liệu đã commit; ghi buffer qua ctx (write_buffer_with, trang của ChunkStore).
    fn update(&mut self, ctx: &mut ChunkUpload, chunk: ChunkId, ops: &[DataOp]);
    /// Ghi các dispatch (có thể indirect) vào compute pass chung.
    fn compute(&self, pass: &mut ChunkCompute, chunk: ChunkId, params: &Self::Params, frame: &FrameInfo);
    /// Vẽ: hoặc vào coverage (Max), hoặc thẳng vào pass chính tại vị trí của chunk.
    fn draw(&self, pass: &mut ChunkDraw, chunk: ChunkId, params: &Self::Params);
    /// Picking đồng bộ trên dữ liệu CPU; mặc định không có.
    fn hit(&self, _chunk: ChunkId, _at: Point) -> Option<Hit> { None }
}
```

- **Đăng ký `renderer.register::<K>()` khi tạo renderer.** Không dựng pipeline giữa frame.
- **`ChunkCompute` và `ChunkDraw` chỉ cho phép:** `dispatch`, `dispatch_indirect`, `draw`, `draw_indirect` trên buffer
  do `ChunkStore` cấp.
  - Mọi buffer indirect có usage `INDIRECT` và được kiểm tra bởi wgpu.
  - Kind không được tạo pass hay đổi render target, nên không phá được thứ tự vẽ hay damage.
- **Readback tuỳ chọn:** `ChunkCompute::read_back(buffer, range, tag)` cấp một khoảng trong belt readback (kiểu
  `gpu_readback_belt.rs` của rerun). Kết quả về UI thread qua `mailbox` thành signal trạng thái, đúng quy tắc "async
  ngoài graph" của `AGENTS.md`.
- **Các mark có sẵn của `gui` cũng là `ChunkKind`.** Một đường code, không có đường riêng cho nội bộ.

### 4.10 Kiểm thử và đo

- **CPU tham chiếu cho mọi compute** (M4 trên kim tự tháp CPU, bins, compact, stack). Test so sánh `cols` và `grid`
  đọc ngược với tham chiếu, bằng nhau từng bit. Xác định được vì không dùng atomic float, và reduction có thứ tự cố
  định.
- **Incremental bằng cold rebuild** (`AGENTS.md`): sau mỗi bước của scenario (append, pan, zoom), dựng lại chunk từ
  đầu rồi so pixel.
- **Kiểm tra M4:** raster line 1 px không AA từ dữ liệu thô và từ M4 phải trùng pixel (định lý của bài báo). Raster có
  AA thì so trong sai số.
- **Verdict:** biểu đồ shadcn-vue nhỏ (unovis SVG) phải giữ hoặc tăng điểm. Ở chế độ thô, nối và đầu mút theo đúng
  `stroke-linejoin`/`stroke-linecap` của SVG.
- **Bench và stress:**
  - 10⁶, 10⁷, 10⁸ điểm; 1, 8, 64 series.
  - Pan và zoom liên tục 120 Hz; streaming 400 kênh × 1 kHz.
  - Ghi thời gian GPU theo chunk bằng timestamp query vào devtools (ADR-0010).
  - Ngân sách cấp phát mỗi frame: không cấp phát ở trạng thái ổn định.

## 5. So sánh phương án

| Câu hỏi | Chọn | Bỏ | Vì sao |
| --- | --- | --- | --- |
| Giảm mẫu | M4 theo cột pixel vật lý, trên kim tự tháp min/max | LTTB, MinMaxLTTB, MinMax thuần, quét O(n) mỗi frame | M4 chính xác theo pixel; LTTB xấp xỉ và tuần tự; MinMax sai ở chỗ nối; kim tự tháp bỏ phụ thuộc vào n |
| Nơi giảm mẫu | GPU compute | CPU rồi upload 2W đỉnh | CPU với kim tự tháp cũng rẻ, nhưng GPU tránh upload mỗi frame, chạy song song nhiều series, và dữ liệu đã nằm sẵn trên GPU. CPU vẫn giữ kim tự tháp cho hover và y tự động |
| Lưu dữ liệu | Storage buffer theo trang | Data texture (rerun) | Không nhắm WebGL; buffer hợp với truy cập tuyến tính và tìm nhị phân |
| Upload | Giữ lại, chỉ ghi đoạn mới | Dựng lại mỗi frame (rerun, Bevy gizmo) | Streaming chỉ thêm đuôi |
| AA | Khoảng cách, mép 1 px, không MSAA | MSAA, alpha-to-coverage | Cùng mô hình với uber-shader; xác định; khớp Chrome |
| Chồng nét | Lớp coverage blend `Max`, composite một lần | Stencil, nối không chồng, vẽ thẳng | Giống ngữ nghĩa tô path của Chrome; giữ AA |
| Độ chính xác x | i64 trên GPU, trừ có mượn | f32 theo khối, hi/lo f32, `SHADER_F64` | Đúng ở mọi mức zoom; f64 chỉ có trên Vulkan |
| Đếm và cull | Prefix sum ổn định | `atomicAdd` lấy chỗ (Bevy) | Giữ thứ tự, xác định, test được |
| Indirect | Chỉ khi GPU quyết định số lượng | Indirect cho mọi thứ, `multi_draw_indirect_count` | Kiểm tra indirect có giá; `_count` thiếu trên Metal và lỗi trên DX12 |
| Picking | CPU đồng bộ (tìm nhị phân, kim tự tháp, lưới) | Id-buffer GPU | Không trễ frame; dùng chung với tooltip và AccessKit; headless xác định |

## 6. Xung đột với kế hoạch hiện tại

1. **Mục 6.3 của tài liệu nghiên cứu bỏ "GPU preprocessing, indirect draw" vì UI chỉ có 10³–10⁴ instance.**
   - Kết luận đó vẫn đúng cho prim UI. Chunk dữ liệu mở lại compute và indirect, nhưng chỉ trong `ChunkStore` và
     `ChunkKind`; uber-pipeline không đổi.
   - Cần một ADR mới: "gui vẽ dữ liệu lớn bằng chunk GPU". ADR này bổ sung cho ADR-0011, không thay thế nó.
2. **Backend GL** (`crates/gui/Cargo.toml:28`).
   - Compute và indirect cần GLES 3.1 / GL 4.3; `_count` và subgroup không có trên GL.
   - Bevy cũng tắt toàn bộ GPU preprocessing trên GL (`gpu_preprocessing.rs:1545-1603`).
   - Đề xuất: gui đòi `DownlevelFlags::COMPUTE_SHADERS | INDIRECT_EXECUTION | VERTEX_STORAGE` khi khởi động, và bỏ GL
     khỏi danh sách backend. Linux không có Vulkan thì dùng lavapipe, như ADR-0011 đã làm cho máy không có GPU.
   - Không giữ đường CPU dự phòng (không tương thích ngược, một đường code).
3. **`downlevel_defaults()` trong `gpu/mod.rs:267`.** Đổi sang xin limit thật của adapter cho buffer, storage và
   compute, cùng các feature tuỳ chọn có lợi: `SUBGROUP`, `TIMESTAMP_QUERY`, `INDIRECT_FIRST_INSTANCE`. Thiết kế không
   bắt buộc feature tuỳ chọn nào.
4. **Thứ tự vẽ trong pass chính.** Hiện tại một pipeline duy nhất. Chunk vẽ thẳng (bar, candle, heatmap, scatter đục)
   chèn thêm pipeline vào giữa pass. `TrackedRenderPass` kiểu Bevy (mục 6.3) bỏ được `set_pipeline` và
   `set_bind_group` thừa.
5. **Mục 6.7.11 ("stroke động trên GPU, segment instanced SDF capsule").** Thiết kế này tổng quát hoá nó. Spinner và
   progress ring dùng chung `chunk_line` cho dữ liệu nhỏ, nhưng vẽ thẳng thay vì qua coverage khi màu đục và không tự
   chồng.
6. **ADR-0011 ghi "instance data written as bytes, without bytemuck".** Mục 6.7.6 của tài liệu nghiên cứu đã đề xuất
   `bytemuck::Pod`. `Params: Pod` của chunk cũng cần nó. `bytemuck` derive không cần `unsafe` trong crate của mình.
7. **Scene bất biến và render thread** (mục 6.7.14). `DataOp` tham chiếu trang `Arc` bất biến, nên bàn giao không sao
   chép. Kim tự tháp CPU nằm ở UI thread (cho hover), còn kim tự tháp GPU tự dựng từ `DataOp`.
8. **Mức invalidate `NeedsChunk`** là mức mới (mục 4.7). Cần thêm vào thiết kế scheduling ở mục 4 của tài liệu nghiên
   cứu.
9. **`crates/shadcn/src/chart.rs`** viết lại trên `plot()`. `chart_summary` (văn bản cho AccessKit) giữ ý, nhưng với
   dữ liệu lớn thì tóm tắt theo thống kê (min, max, cuối cùng, xu hướng) thay vì liệt kê từng điểm.

## 7. Rủi ro

- **Kiểm tra indirect của wgpu** thêm một compute pass mỗi lô indirect. Thiết kế đã hạn chế indirect, nên cần đo
  `compact` của scatter khi bật và tắt (tắt chỉ để đo, không để chạy).
- **lavapipe trên CI** chạy compute đúng nhưng chậm. Test so bit vẫn chạy được; bench GPU phải chạy trên máy thật.
- **Biên cột phải trùng pixel vật lý.** Thay đổi scale (màn hình HiDPI khác, kéo cửa sổ sang màn hình khác) làm đổi W.
  Chunk phải bẩn khi `scale` đổi. Transform không nguyên của tổ tiên phá tính chính xác theo cột trong lúc animate.
- **NaN và khoảng trống.**
  - NaN trong y là ngắt nét.
  - Khoảng trống lớn theo x (vượt `gap_ticks` của series) cũng là ngắt.
  - M4 phải mang cờ ngắt theo cột, nếu không sẽ nối sai qua chỗ trống.
- **Độ chính xác của y.** f32 tương đối đủ cho đa số dữ liệu. Series cần hơn 24 bit trong khoảng nhìn thấy phải chọn
  `Split`. Nên có debug assert ở `append` khi phát hiện mất chính xác.
- **Bộ nhớ coverage.** Vùng 3.000 × 1.000 × 4 kênh × 1 byte ≈ 12 MB mỗi 4 series. Nhiều biểu đồ lớn cùng lúc phải
  qua ngân sách byte của pool layer. Chunk ra khỏi màn hình thì trả texture.
- **8 bit coverage** đủ cho AA. Line mảnh dưới 1 px với alpha nhỏ có thể bị lượng tử hoá; khi đó dùng `R16Unorm`
  (cần kiểm tra hỗ trợ blend trên từng backend).
- **Workgroup memory 16352 byte** là trần thấp nhất (Metal). Reduction 64 luồng × (min, max) × 4 byte nằm xa dưới
  trần đó.
- **TDR/watchdog** khi một dispatch quá dài: kim tự tháp giới hạn công việc mỗi cột. Riêng `pyramid_update` cho lần
  nạp đầu 10⁸ điểm phải chia thành nhiều submit theo trang.
- **Chưa kiểm chứng:** thuật toán bên trong LightningChart; aggregation của biểu đồ chuỗi thời gian rerun; Plotly bật
  `snap` theo ngưỡng; nội dung gốc luận văn LTTB. Không phần nào của thiết kế dựa trên những điều này.
- **Lỗi wgpu #7974** (`multi_draw_indirect_count` trên DX12): không ảnh hưởng, vì thiết kế không dùng `_count`.

## 8. Nguồn

**Mã nguồn trong `references/`:**

- rerun 5a8759e: `crates/ui_tools/re_renderer/src/renderer/{lines,point_cloud,mod}.rs`, `src/allocator/*`,
  `src/draw_phases/{mod,picking_layer}.rs`, `src/view_builder.rs`, `src/device_caps.rs`, `shader/lines.wgsl`,
  `shader/utils/{size,sphere_quad}.wgsl`.
- wgpu 30.0.0: `wgpu-types/src/{features,limits,instance}.rs`, `wgpu-hal/src/{vulkan,metal,dx12,gles}/{adapter,command}.rs`,
  `wgpu-hal/src/metal/icb.rs`, `wgpu-core/src/indirect_validation/`, `wgpu/src/util/belt.rs`.
- bevy 8c3f961: `crates/bevy_render/src/batching/gpu_preprocessing.rs`,
  `crates/bevy_pbr/src/render/{mesh_preprocess,build_indirect_params,allocate_uniforms}.wesl`,
  `crates/bevy_render/src/render_resource/sparse_buffer_vec.rs`,
  `crates/bevy_gizmos_render/src/{lib.rs,lines.wesl,line_joints.wesl}`.

**Tài liệu và mã nguồn trên mạng:**

- M4: <https://www.vldb.org/pvldb/vol7/p797-jugel.pdf>
- MinMaxLTTB: <https://arxiv.org/abs/2305.00332>
- tsdownsample: <https://github.com/predict-idlab/tsdownsample>
- LTTB: <http://hdl.handle.net/1946/15343>, <https://github.com/sveinn-steinarsson/flot-downsample>
- uPlot: <https://github.com/leeoniya/uPlot/blob/master/src/paths/linear.js>
- SciChart: <https://www.scichart.com/documentation/js/current/typedoc/enums/eresamplingmode.html>
- deck.gl: <https://github.com/visgl/deck.gl/blob/master/modules/layers/src/path-layer/path-layer.ts>,
  <https://github.com/visgl/deck.gl/blob/master/docs/developer-guide/fp64.md>
- regl-line2d và regl-scatter2d: <https://github.com/gl-vis/regl-line2d>, <https://github.com/gl-vis/regl-scatter2d>
- point-cluster: <https://github.com/dy/point-cluster>
- Datashader: <https://datashader.org/getting_started/Pipeline.html>
- matplotlib: <https://matplotlib.org/stable/users/explain/artists/performance.html>
- Bài viết về vẽ line:
  - Rye Terrell: <https://wwwtyro.net/2019/11/18/instanced-lines.html>
  - Matt DesLauriers: <https://mattdesl.svbtle.com/drawing-lines-is-hard>
  - Inigo Quilez: <https://iquilezles.org/articles/distfunctions2d>
- MapLibre line shader: <https://cdn.jsdelivr.net/npm/maplibre-gl@5.24.0/src/shaders/glsl/line_sdf.vertex.glsl>
- Cesium RTE: <https://cesium.com/downloads/cesiumjs/releases/b28/Documentation/czm_translateRelativeToEye.html>
- Polygon tự cắt không blend hai lần:
  <https://webglfundamentals.org/webgl/lessons/webgl-qna-don-t-blend-a-polygon-that-crosses-itself.html>
