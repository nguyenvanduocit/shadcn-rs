# Chất lượng text tốt nhất cho `gui` trên mọi desktop (2026-11-21)

Phạm vi: subpixel (LCD) AA trên GPU, hiệu chỉnh gamma và contrast, hinting và vị trí subpixel, variable font lúc
chạy, emoji màu, và lúc nào chuyển từ bitmap atlas sang vẽ đường cong (Slug). Kết quả là một thiết kế đích cụ thể,
những chỗ nó đụng với kế hoạch hiện tại, và rủi ro.

Nguồn đã đọc: `AGENTS.md`, `docs/research-2026-11-21.md` mục 7, `crates/gui/src/text.rs`, `crates/gui/src/gpu/`,
`references/zed` (gpui_wgpu), `references/wgpu`, `references/vello/glifo`, `references/parley`,
`references/cosmic-text`, `references/makepad`, `references/alacritty`, các crate skrifa 0.49, swash 0.2.10,
zeno 0.3.3 trong cargo registry. Mã nguồn Chromium và Skia đọc trực tiếp từ googlesource (link ở cuối mỗi mục).

---

## 0. Kết luận ngắn

1. **Một đường raster duy nhất cho mọi OS:** skrifa đọc outline (có hinting khi cần), mình tự raster coverage trên
   CPU, cache vào atlas trên GPU. Mỗi OS có một bộ tham số "giống Chrome trên OS đó": kiểu AA, hinting, số bin
   subpixel, bảng gamma/contrast, độ phồng nét (dilation).
2. **Gamma/contrast làm đúng như Skia:** dùng chính thuật toán `SkMaskGamma` (bảng "preblend"), với tham số Chrome
   dùng cho từng OS. Bảng là một texture nhỏ 256×8, tra trong fragment shader. Màu chữ không nằm trong khoá atlas.
   Công thức DirectWrite của Zed là phương án thứ hai, chỉ giữ nếu verdict cho thấy nó đẹp hơn rõ ràng.
3. **LCD subpixel có làm**, trên Windows và Linux, khi người dùng bật trong OS. Dùng dual-source blending.
   Mẹo: cả pipeline dùng chung một blend state dual-source, nên vẫn là **một pipeline** cho mọi primitive.
   Thiếu tính năng thì rơi về grayscale. macOS luôn grayscale.
4. **Hinting:** chỉ ở scale 1x (và scale lẻ dưới 2), kiểu nhẹ (chỉ trục dọc), dùng autohinter của skrifa.
   Từ 2x trở lên: không hint, 4 bin subpixel ngang.
5. **Variable font:** đặt `opsz` = cỡ chữ (px CSS) và `wght` lúc chạy qua Parley. Bỏ sáu face Inter tĩnh.
   Khoá atlas chứa id của "instance" (bộ toạ độ trục đã intern).
6. **Emoji:** COLRv1/COLRv0 vẽ bằng skrifa `ColorPainter` vào RGBA; sbix/CBDT thu nhỏ bằng bộ lọc tốt.
   Tất cả vào trang atlas màu premultiplied.
7. **Bitmap hay đường cong:** atlas khi cỡ ≤ 128 px thiết bị, transform chỉ tịnh tiến hoặc scale tĩnh, trục variable
   không animate. Ngoài các trường hợp đó dùng Slug (đường cong trên GPU), không hint, không LCD.

---

## 1. Hiện trạng trong repo

- **Raster:**
  - Glyph raster qua `SwashCache::get_image_uncached` (`crates/gui/src/text.rs:594-596`).
  - cosmic-text bật hint mặc định, trừ khi có cờ `DISABLE_HINTING` (`references/cosmic-text/src/swash.rs:37`).
    `gui` không đặt cờ này.
  - swash luôn hint với `lcd_subpixel: Horizontal, preserve_linear_metrics: true`, tức chỉ hint trục dọc
    (`swash-0.2.10/src/scale/hinting_cache.rs:27-30`).
  - Inter.ttf của mình có `prep` và `gasp` nhưng **không có `fpgm`** (đã kiểm bảng font). Engine `AutoFallback`
    chọn bộ thông dịch TrueType khi `fpgm` hoặc `prep` khác rỗng (`skrifa-0.49.0/src/outline/hint.rs:47-58`).
    Vì vậy Inter hiện bị "hint" bằng bộ thông dịch gần như không có lệnh, tức là thực tế không hint.
  - Trục của Inter.ttf: `opsz` 14–32, `wght` 100–900. GeistMono: `wght` 100–900.
- **Atlas:**
  - Coverage dùng `R8Unorm`, glyph màu dùng `Rgba8Unorm` premultiplied (`crates/gui/src/gpu/mod.rs:395`,
    `mod.rs:706-718`).
  - `SubpixelMask` của swash bị xếp chung vào trang màu (`mod.rs:709`). Chưa có đường LCD thật.
  - Khi đầy, trang gấp đôi và xoá sạch (`crates/gui/src/gpu/atlas.rs:72-84`). Chưa có nhiều trang.
- **Shader:**
  - `KIND_MONO` làm `premul(color) * coverage` (`crates/gui/src/gpu/shaders.wgsl`, nhánh `KIND_MONO`).
    Không có hiệu chỉnh gamma hay contrast.
- **Blend:**
  - `One, OneMinusSrcAlpha` trên surface `Bgra8Unorm`/`Rgba8Unorm`, không bao giờ dùng view sRGB
    (`mod.rs:217-225`, `mod.rs:329-356`). Tức là trộn trong giá trị đã mã hoá sRGB, giống Skia.
    **Giữ nguyên điều này** (xem mục 3).
- **Key:** `CacheKey` của cosmic-text gồm font id, glyph id, cỡ (bit f32), bin x/y, weight và cờ. Không có toạ độ
  variable tuỳ ý, nên mới cần sáu face Inter tĩnh theo `opsz` (`text.rs`, `INTER_OPTICAL`).

---

## 2. Subpixel (LCD) antialiasing

### 2.1 Chrome/Skia làm gì

- **Khi nào Chrome tắt LCD text.** Đây là enum `LCDTextDisallowedReason` trong
  `cc/raster/lcd_text_disallowed_reason.h`
  (https://chromium.googlesource.com/chromium/src/+/main/cc/raster/lcd_text_disallowed_reason.h):
  - `kSetting`: tắt trong cài đặt.
  - `kBackgroundColorNotOpaque`, `kContentsNotOpaque`: layer không đục.
  - `kNonIntegralTranslation`, `kNonIntegralXOffset`, `kNonIntegralYOffset`: layer dời một khoảng lẻ pixel.
  - `kWillChangeTransform`, `kTransformAnimation`: transform sắp đổi hoặc đang animate.
  - `kPixelOrColorEffect`: có opacity hay filter.

  Tóm lại: LCD chỉ dùng khi chữ được vẽ thẳng lên một nền đục, ở vị trí nguyên pixel, không có hiệu ứng.
- **Cỡ tối đa.** Skia bỏ LCD khi cỡ chữ > 48 px (`SK_MAX_SIZE_FOR_LCDTEXT 48`, `src/core/SkScalerContext.cpp:1187-1201`).
  Khi đó nó sinh A8 từ mask LCD.
- **Bố cục subpixel.** Skia hỗ trợ RGB/BGR, ngang/dọc (`kLCD_BGROrder_Flag`, `kLCD_Vertical_Flag`,
  `SkScalerContext.cpp:1268-1300`). Nếu không biết bố cục (`kUnknown_SkPixelGeometry`) thì dùng grayscale.
- **Windows** (`ui/gfx/font_render_params_win.cc`,
  https://chromium.googlesource.com/chromium/src/+/main/ui/gfx/font_render_params_win.cc):
  - Bật AA và subpixel positioning khi `SPI_GETFONTSMOOTHING` bật.
  - Chỉ dùng ClearType khi `SPI_GETFONTSMOOTHINGTYPE == FE_FONTSMOOTHINGCLEARTYPE`.
  - Bố cục đọc từ registry `PixelStructure` (0 none, 1 RGB, 2 BGR). Thiếu thì dùng `SPI_GETFONTSMOOTHINGORIENTATION`.
    Thiếu cả hai thì là none.
  - Hinting cố định `HINTING_MEDIUM`. Không dùng autohinter.
  - Gamma và contrast lấy từ registry nếu bật feature `kUseGammaContrastRegistrySettings`, không thì dùng hằng số
    lúc build.
  - Cache bị xoá khi nhận `WM_SETTINGCHANGE`.
- **Linux** (`ui/gfx/font_render_params_linux.cc`,
  https://chromium.googlesource.com/chromium/src/+/main/ui/gfx/font_render_params_linux.cc):
  - Giá trị nền lấy từ GTK (`LinuxUi::GetDefaultFontRenderParams`), rồi fontconfig `FcFontMatch` theo từng font.
    fontconfig quyết định antialias, rgba, hintstyle, lcdfilter.
  - Subpixel positioning chỉ bật khi `device_scale_factor > 1` (Chrome OS: chỉ khi scale lẻ).
  - Khi bật subpixel positioning, hinting bị hạ xuống `HINTING_NONE`, vì "hinting dời glyph theo chiều ngang thì
    xung đột với subpixel positioning". Ngoại lệ: giữ slight nếu bật feature `kSlightHintingWithSubpixelPositioning`.
- **macOS:**
  - Từ Mojave, LCD tắt mặc định. Skia vẫn có nhánh LCD, nhưng `SkCTFontGetSmoothBehavior` chỉ còn làm phồng nét,
    không còn tách kênh màu.
  - Chrome trên mac raster bằng CoreText. Nó vẽ đen trên trắng với `CGContextSetShouldSmoothFonts`, rồi tuyến tính
    hoá bằng bảng `gLinearCoverageFromCGLCDValue`
    (`src/ports/SkScalerContext_mac_ct.cpp:190-262, 476-495`,
    https://skia.googlesource.com/skia/+/main/src/ports/SkScalerContext_mac_ct.cpp).
  - Kết quả: chữ trên mac Chrome **dày hơn** outline thật một chút. Đây là "stem darkening" của CoreText.

### 2.2 WebRender

- Tài liệu `doc/text-rendering.md` (https://docs.rs/crate/webrender/0.69.0/source/doc/text-rendering.md):
  - Grayscale: `text_color * mask.a` với blend `ONE, ONE_MINUS_SRC_ALPHA`.
  - Subpixel: `text_color * mask + (1 - text_color.a * mask) * dest`, theo từng kênh.
    "Subpixel text blending is only supported for opaque destinations."
- Ba cách cài trên GL:
  1. `glBlendColor` với màu chữ là hằng blend, nên mỗi màu chữ là một draw call.
  2. Hai pass: `ZERO, ONE_MINUS_SRC_COLOR` rồi `ONE, ONE`.
  3. Dual-source (`ARB_blend_func_extended`): gộp hai pass làm một.
- Gamma của WebRender là bản port bảng gamma của Skia sang Rust (`wr_glyph_rasterizer/src/gamma_lut.rs`,
  https://doc.servo.org/src/wr_glyph_rasterizer/gamma_lut.rs.html). Đây là tham khảo trực tiếp khi port `SkMaskGamma`.

### 2.3 Zed và Alacritty

- **Zed:**
  - Pipeline LCD riêng, `references/zed/crates/gpui_wgpu/src/shaders_subpixel.wgsl:22-55`.
  - Shader xuất `@blend_src(0) = (color.rgb, 1)` và `@blend_src(1) = color.a * alpha_rgb`.
  - Blend màu là `Src1, OneMinusSrc1`; blend alpha là `One, OneMinusSrcAlpha`
    (`references/zed/crates/gpui_wgpu/src/wgpu_renderer.rs:923-935`).
  - Có `is_bgr` đảo kênh trong shader.
  - Mask LCD lấy từ swash `Format::subpixel_bgra()`
    (`references/zed/crates/gpui_wgpu/src/cosmic_text_system.rs:543-549`). Glyph màu là RGBA. Glyph đơn sắc được
    nhân ra 4 kênh khi đang ở chế độ LCD (`cosmic_text_system.rs:499-506`).
  - Thiếu `DUAL_SOURCE_BLENDING` thì tắt LCD (`references/zed/crates/gpui_wgpu/src/wgpu_context.rs:440-451`).
    Có thêm guard vì một crash khi cờ và feature của device lệch nhau (`wgpu_renderer.rs:731-752`).
- **Alacritty:**
  - Dùng `SRC1_COLOR, ONE_MINUS_SRC1_COLOR` khi có extension.
  - Không có thì chia làm 3 pass (`references/alacritty/alacritty/src/renderer/text/gles2.rs:396-416`,
    `glsl3.rs:52`).

### 2.4 Dual-source blending trong wgpu

- Tài liệu feature (`references/wgpu/wgpu-types/src/features.rs:1490-1505`): hỗ trợ trên GLES (khi có
  `GL_EXT_blend_func_extended`), Metal (MSL 1.2+), Vulkan (`dualSrcBlend`), DX12 và WebGPU.
- Từng backend:
  - **DX12:** luôn có (`references/wgpu/wgpu-hal/src/dx12/adapter.rs:560`).
  - **Metal:** cần MSL ≥ 1.2 và cờ phần cứng (`references/wgpu/wgpu-hal/src/metal/adapter.rs:1422-1424`).
  - **Vulkan:** theo `dualSrcBlend` của thiết bị (`references/wgpu/wgpu-hal/src/vulkan/adapter.rs:466, 982`).
    Gần như mọi GPU desktop đều có. Cần kiểm lavapipe trong CI; mình tin là có nhưng chưa thấy tận mắt.
  - **GL/GLES:** cần `GL_EXT_blend_func_extended` hoặc `GL_ARB_blend_func_extended`
    (`references/wgpu/wgpu-hal/src/gles/adapter.rs:516-519`).
- Ràng buộc:
  - Chỉ một color target.
  - WGSL cần `enable dual_source_blending;` và `@blend_src(0|1)`. Vì vậy phải có hai shader module, cả hai build
    sẵn lúc khởi động.
- Fallback khi không có:
  - Grayscale (Zed). Đây là lựa chọn của mình. Máy desktop thiếu tính năng này hiếm đến mức không đáng thêm một
    đường hai pass.
  - Hai pass (WebRender) bị bác: nó nhân đôi số draw và phá thứ tự vẽ một pipeline.

### 2.5 Raster mask LCD

- **zeno (dùng trong swash):** "subpixel" là ba lần raster outline dời ±0.3 px, không có bộ lọc FIR
  (`zeno-0.3.3/src/mask.rs:27-29, 266-276`). Cách này gần với "Harmony" của FreeType.
- **FreeType có hai cách:**
  - Kiểu ClearType: raster ×3 theo chiều ngang rồi lọc FIR 5 nhịp. Mặc định `[0x08, 0x4D, 0x56, 0x4D, 0x08]`/256,
    bản light là `[0, 0x55, 0x56, 0x55, 0]`.
  - Harmony: dời outline theo vị trí từng subpixel.
  - Nguồn: https://freetype.org/freetype2/docs/reference/ft2-lcd_rendering.html.
    Câu trích: "Using the subpixel coverages unfiltered can create severe color fringes".
- **Chọn:** raster ×3 ngang, lọc FIR theo `lcdfilter` của hệ thống (mặc định `default`). Đây là cách FreeType trong
  Chrome Linux làm và gần ClearType của Windows. Bitmap rộng thêm 1 px mỗi bên do bộ lọc lan ra.

### 2.6 Mặc định theo nền tảng và cách đọc cài đặt người dùng

Mọi API dưới đây phải gọi được mà không cần `unsafe` trong crate của mình.

| | macOS | Windows | Linux |
| --- | --- | --- | --- |
| AA mặc định | grayscale | LCD nếu `FontSmoothing` bật và `FontSmoothingType` = 2 (ClearType); không thì grayscale | theo cài đặt; GNOME mặc định grayscale |
| Bố cục subpixel | — | `PixelStructure` theo màn hình, rồi `FontSmoothingOrientation` | `Xft/RGBA`, `font-rgba-order`, fontconfig `rgba` |
| Bộ lọc LCD | — | FIR default | `lcdfilter` (default/light/none) |
| Đọc từ đâu | `AppleFontSmoothing` (NSUserDefaults qua objc2-foundation, chỉ đọc) | registry qua crate `winreg`: `HKCU\Control Panel\Desktop` và `HKCU\Software\Microsoft\Avalon.Graphics\<DISPLAY>` | X11: XSETTINGS qua `x11rb`; Wayland: xdg-desktop-portal `Settings.Read` qua `zbus` (`org.gnome.desktop.interface`: `font-antialiasing`, `font-rgba-order`, `font-hinting`); KDE: `kdeglobals` (`XftSubPixel`, `XftHintStyle`) |
| Đọc lại khi | cửa sổ lấy lại focus | lấy lại focus, đổi màn hình (registry không có thông báo an toàn) | signal `SettingChanged` của portal, `PropertyNotify` XSETTINGS |

- Không gọi `SystemParametersInfoW` trực tiếp vì nó là `unsafe`. Chrome cũng đọc `PixelStructure` từ registry,
  nên đọc registry là đúng nguồn.
- fontique dùng fontconfig qua FFI (`references/parley/fontique/src/backend/fontconfig.rs:89-160`) nhưng không lộ ra
  rgba/hintstyle/lcdfilter. Muốn đọc theo từng font như Chrome thì gửi PR lên fontique để thêm các trường đó vào
  font đã match. Cho tới khi PR vào, dùng giá trị chung của desktop.
- Nhiều màn hình: tham số là của từng cửa sổ, theo màn hình nó đang nằm. Đổi màn hình thì vẽ lại hết text.
- Màn OLED (sắp xếp subpixel tam giác hay PenTile) không có giá trị RGB/BGR đúng nghĩa. Mình chỉ theo đúng điều
  người dùng đã cài trong OS; không bao giờ tự bật LCD.

### 2.7 Điều kiện bật LCD trong `gui`

Một glyph được vẽ LCD khi **tất cả** điều kiện sau đúng:

- Cửa sổ ở chế độ LCD (mục 2.6) và device có dual-source.
- Glyph vẽ thẳng vào target chính. Target chính luôn đục (`CompositeAlphaMode::Opaque`, `mod.rs:236-239`).
  Glyph trong layer texture (`KIND_LAYER`: opacity < 1, filter, mask, transform) hay trong text-through thì vẽ
  grayscale, giống `kContentsNotOpaque` / `kPixelOrColorEffect`.
- Cỡ ≤ 48 px thiết bị, như Skia.
- Transform tới màn hình chỉ là tịnh tiến nguyên pixel. Scroll offset phải snap về pixel thiết bị khi trong vùng
  có text LCD (`kNonIntegralTranslation`).
- Không có animation transform hay scale đang chạy trên tổ tiên.

**Có thể hơn Chrome:** Chrome mất LCD trong mọi layer composite không đục, ví dụ một vùng scroll không có nền.
Ở mình, frame buffer luôn đục, nên chữ trên nền trong suốt nhưng không nằm trong layer vẫn giữ LCD. Nếu verdict
cho thấy chỗ đó đẹp hơn thì ghi vào `crates/shadcn/verdict/better.tsv`.

---

## 3. Gamma, contrast, stem darkening, không gian trộn

### 3.1 Chrome dùng tham số gì

Lấy từ `skia/BUILD.gn:118-150` của Chromium
(https://chromium.googlesource.com/chromium/src/+/main/skia/BUILD.gn). Chú thích ở đó ghi: "settings for text
blitting, chosen to approximate the system browser".

| OS | `SK_GAMMA_EXPONENT` | `SK_GAMMA_CONTRAST` |
| --- | --- | --- |
| Linux, ChromeOS | 1.2 | 0.2 |
| Windows | `SK_GAMMA_SRGB` | 1.0 (hoặc giá trị registry, mục 2.1) |
| macOS | `SK_GAMMA_SRGB` | 0.0 |
| Android | 1.4 (và `SK_GAMMA_APPLY_TO_A8`) | 0.0 |

### 3.2 Thuật toán của Skia

`SkTMaskGamma_build_correcting_lut` (`src/core/SkMaskGamma.cpp:74-125`,
https://skia.googlesource.com/skia/+/main/src/core/SkMaskGamma.cpp):

1. Với mỗi mức sáng `src` của màu chữ (lượng tử 3 bit mỗi kênh, `SkMaskGamma` = `SkTMaskGamma<3,3,3>`),
   đoán nền là `dst = 1 - src`.
2. Contrast giảm dần về 0 khi chữ sáng dần: `adjustedContrast = contrast * linDst`.
3. Với mỗi coverage `a`:
   - `a' = a + (1 - a) * c * a`.
   - Tính màu mong muốn trong không gian tuyến tính: `linOut = linSrc * a' + (1 - a') * linDst`.
   - Đổi ngược về không gian mã hoá. Ghi vào bảng `(out - dst) / (src - dst)`, tức coverage mà phép blend thường
     cần để ra đúng `out`.

Thêm hai chi tiết:

- Với mask A8, màu được quy về một độ sáng duy nhất (`SkScalerContext.cpp:78-83`).
- Chrome bật "fake gamma" và "boost contrast" cho text vẽ lên thiết bị (`SkScalerContext.cpp:1330-1338`), nên bảng
  này áp cho cả grayscale lẫn LCD.

Tài liệu Skia "The Raster Tragedy" (https://docs.skia.org/docs/dev/design/raster_tragedy/) xác nhận hai điều.
Skia trộn trong không gian mã hoá của đích, không tuyến tính hoá. Còn với subpixel mask, "linear blending in a linear
encoding is more or less required to avoid color fringing". Bảng preblend làm việc đó bằng cách chỉnh coverage
theo từng kênh.

### 3.3 Zed (DirectWrite)

- Hàm `apply_contrast_and_gamma_correction`, port từ `dwrite.hlsl` của Windows Terminal (MIT)
  (`references/zed/crates/gpui_wgpu/src/shaders.wgsl:31-77`). Bảng 13 tỉ lệ gamma 1.0–2.2 nằm ở
  `references/zed/crates/gpui/src/platform.rs:1763-1792`.
- Mặc định: gamma 1.8, contrast grayscale 1.0, contrast subpixel 0.5, chỉnh được qua biến môi trường
  (`references/zed/crates/gpui_wgpu/src/wgpu_renderer.rs:2543-2560`).
- Tính bằng công thức trong shader, không cần bảng. Nhưng nó là mô hình của DirectWrite, không phải của Skia, nên
  không khớp Chrome trên Linux hay macOS.

### 3.4 Stem darkening và cái "dày" của macOS

- Pathfinder đo và mô phỏng lại độ phồng nét của macOS High Sierra (`servo/pathfinder`, `content/src/effects.rs:29-40`):
  - Phồng theo x: `0.0121 × ppem` px; theo y: `0.0121 × 1.25 × ppem` px.
  - Mỗi chiều tối đa 0.3 px.
  - Chỉ áp tới 72 ppem.
- glifo của vello đã có `FontEmbolden` (phồng outline bằng stroke kurbo) và đưa nó vào khoá cache
  (`references/vello/glifo/src/atlas/key.rs`, các trường `embolden_*`). Đây là cơ chế mình dùng lại.
- Chỉ áp trên macOS khi `AppleFontSmoothing` khác 0, để giống CoreText trong Chrome.

### 3.5 Không gian trộn

- **Giữ blend trong giá trị sRGB đã mã hoá** (surface unorm, `mod.rs:217-225`). Lý do:
  - Chrome làm thế, nên mọi thứ khác (viền, gradient, shadow) đã khớp verdict.
  - Bảng preblend của Skia được tính **cho đúng** kiểu blend này.
- Trộn tuyến tính (view sRGB) sẽ làm chữ đen trên nền trắng mảnh đi và lệch Chrome. Bác.

### 3.6 Thiết kế

1. **Bảng gamma:**
   - Lúc khởi động, sinh bảng `R8Unorm` 256 × 8: hàng là mức sáng (3 bit), cột là coverage. Thuật toán y hệt
     `SkTMaskGamma_build_correcting_lut`, tham số theo OS ở mục 3.1. Trên Windows dùng giá trị registry nếu có.
   - Fragment shader tra `textureLoad(gamma_lut, vec2(cov * 255, lum_bucket))`. Grayscale tra một lần theo độ sáng
     của màu chữ (công thức `SkComputeLuminance`). LCD tra ba lần, theo giá trị từng kênh.
   - Màu chữ không vào khoá atlas. Skia phải đưa độ sáng vào descriptor; mình không cần.
2. **Thứ tự xử lý:** raster → FIR (nếu LCD) → atlas → bảng gamma trong shader → blend.
   Bảng gamma luôn là bước cuối trước blend, như Raster Tragedy yêu cầu.
3. **Phương án thử:** công thức DirectWrite của Zed, với cùng hai uniform (gamma, contrast). Cả hai đều chạy được
   qua cờ devtools. Verdict so cả hai với Chrome; chỉ giữ cái nào đẹp hơn và ghi lý do vào `better.tsv` kèm một ADR.

---

## 4. Hinting và vị trí subpixel

### 4.1 Nguồn

- **skrifa 0.49:**
  - Engine: `Interpreter`, `Auto`, `AutoFallback` (`skrifa-0.49.0/src/outline/hint.rs:38-60`).
  - Target: `Smooth { mode, symmetric_rendering, preserve_linear_metrics }`, với `SmoothMode` là `Normal`, `Light`,
    `Lcd`, `VerticalLcd` (`hint.rs:92-171`).
- **glifo:**
  - Chỉ hint trục dọc, và chỉ khi transform là scale đều, không xoay hay nghiêng
    (`references/vello/glifo/src/glyph.rs:1008-1014`).
  - Tuỳ chọn `AutoFallback` + `Smooth{Lcd, preserve_linear_metrics: true}` (`glyph.rs:1798-1805`).
  - 4 bin subpixel ngang (`references/vello/glifo/src/atlas/key.rs:24`).
- **GPUI:** 4 × 1 bin (`references/zed/crates/gpui/src/text_system.rs:50-53`).
- **Chrome Linux:** không subpixel positioning ở 1x, có hint (thường hintslight); ở >1x thì có subpixel positioning
  và hint = none (mục 2.1).
- **Chrome Windows:** subpixel positioning luôn bật khi smoothing bật. Raster bằng DirectWrite.
- **FreeType `FT_LOAD_TARGET_LIGHT`:** chỉ snap trục Y, "either by the native font driver … or by the auto-hinter"
  (https://freetype.org/freetype2/docs/reference/ft2-glyph_retrieval.html).

### 4.2 Thiết kế

| | Hinting | Bin subpixel x | Ghi chú |
| --- | --- | --- | --- |
| scale ≥ 2 (mọi OS) | không | 4 | macOS gần như luôn ở đây |
| Linux, scale < 2, không phải 1 | không | 4 | giống Chrome (>1 thì none) |
| Linux, scale 1 | `Engine::Auto` + `SmoothMode::Light`, `preserve_linear_metrics: true` (hoặc theo `hintstyle`) | 1: gốc glyph làm tròn pixel nguyên | giống Chrome |
| Windows, scale < 2 | `Auto` + `Light` (hoặc `Lcd` khi LCD), giữ metric tuyến tính | 4 | DirectWrite chỉ snap dọc ở chế độ natural |

- **Bắt buộc `Engine::Auto`, không dùng `AutoFallback`.** Inter có `prep` nhưng không có `fpgm`, nên
  `AutoFallback` sẽ chọn bộ thông dịch rỗng (mục 1).
- **Giữ metric tuyến tính.** Hinting không được đổi advance, để layout (ADR-0006, phân số) không phụ thuộc hinting.
  Chrome Linux ở 1x làm tròn gốc glyph, nên ở đúng chế độ đó mình làm tròn gốc glyph lúc vẽ, không lúc layout.
- **Bin y:** 1 với text ngang, vì baseline đã snap pixel (ADR-0005/0006). Text dọc hay xoay đi đường Slug (mục 6).
- **Cache instance hinting** theo (font, ppem, toạ độ trục), giữ tối đa vài chục cái như
  `MAX_CACHED_HINT_INSTANCES = 16` của glifo (`references/vello/glifo/src/glyph.rs:2182`).

---

## 5. Variable font lúc chạy

- Parley trả `Run::normalized_coords()` và `Run::synthesis()` cho mỗi run
  (`references/parley/parley/src/layout/run.rs:108-114`).
- Parley **không tự đặt `opsz`.** fontique chỉ biết font có trục đó hay không
  (`references/parley/fontique/src/font.rs:191-197`). Vì vậy mình phải tự thêm
  `FontVariation { tag: opsz, value: font_size_css_px }`, kẹp vào khoảng của trục. Chrome làm thế với
  `font-optical-sizing: auto`: lấy cỡ chữ theo px CSS, không theo pixel thiết bị.
- `wght` đi từ `font-weight` qua matching của fontique. Bold tổng hợp (`Synthesis`) chỉ dùng khi font không có trục.
- **Khoá atlas:**
  - Mỗi bộ (blob font, chỉ số trong collection, toạ độ chuẩn hoá F2Dot14) được intern thành `InstanceId(u32)`.
  - Khoá glyph:
    `{instance: InstanceId, glyph: u32, ppem_bits: u32, hint: HintMode, mode: Gray | LcdRgb | LcdBgr | LcdVrgb | LcdVbgr, x_bin: u8, embolden: u16 (mã hoá), skew: bool}`.
  - Khoá này nhỏ, `Copy`, so sánh rẻ. glifo phải chia map hai tầng vì giữ toạ độ ngay trong khoá
    (`references/vello/glifo/src/atlas/key.rs`, chú thích trên `GlyphCacheKey`); mình tránh được việc đó.
- **Hệ quả:** sáu file `crates/gui/assets/inter-opsz/*.ttf` và bảng `INTER_OPTICAL` bị xoá. Phần "face tĩnh" của
  ADR-0005 bị một ADR mới thay thế (đã có trong kế hoạch mục 7.2).
- **Trục đang animate** (ví dụ `wght` chuyển 400 → 600): mỗi frame là một instance mới, atlas sẽ bị xả liên tục.
  Trong lúc animate, glyph đi đường Slug. Khi dừng, quay về atlas.

---

## 6. Emoji màu và ranh giới bitmap / đường cong

### 6.1 Emoji

- **Nguồn theo OS:** Apple Color Emoji (sbix), Segoe UI Emoji (COLR), Noto Color Emoji (CBDT, hoặc COLRv1 ở bản mới).
  skrifa đọc COLR qua `src/color/` và bitmap strike theo thứ tự sbix → CBDT → CBLC (`skrifa-0.49.0/src/bitmap.rs`).
- **swash** chỉ vẽ COLRv0 (`Source::ColorOutline`) và bitmap
  (`references/zed/crates/gpui_wgpu/src/cosmic_text_system.rs:528-536`). COLRv1 cần gradient (kể cả sweep) và
  phép ghép lớp. glifo làm việc này trong `references/vello/glifo/src/colr.rs`.
- **Thiết kế:**
  - COLRv0/v1 đi qua skrifa `ColorPainter`, vẽ bằng vello_cpu (có sweep gradient) vào RGBA premultiplied.
    Màu foreground (palette index 0xFFFF) vào khoá, như `context_color_packed` của glifo.
  - sbix/CBDT: chọn strike nhỏ nhất ≥ ppem cần vẽ, rồi thu nhỏ trên CPU bằng bộ lọc tốt (box hoặc Lanczos) đúng cỡ
    thiết bị. Không phóng to bằng sampler bilinear lúc vẽ.
  - Emoji không qua bảng gamma, không LCD. Trong pipeline dual-source thì `blend_src(1) = vec4(alpha)`.
  - Trang atlas màu `Rgba8Unorm` premultiplied như hiện nay, nhưng có nhiều trang.

### 6.2 Bitmap hay Slug

- **Hiện trạng các bên:**
  - glifo giới hạn cache bitmap ở `max_cached_font_size: 128.0`
    (`references/vello/glifo/src/atlas/cache.rs:69`).
  - makepad mặc định vẽ **mọi** chữ bằng Slug (`slug_min_dpxs_per_em: 0.0`,
    `references/makepad/draw/src/text/fonts.rs:67-69, 119`). Dữ liệu đường cong ở
    `references/makepad/libs/font_core/src/slug.rs`, shader ở `references/makepad/draw/src/shader/draw_glyph.rs`
    (có dilation).
  - HarfBuzz 14.0 (2026-04) có thư viện `hb-gpu` cài Slug, kèm shader WGSL/GLSL/MSL/HLSL. Bản 14.3 vẫn ghi là
    experimental (https://harfbuzz.github.io/harfbuzz-hb-gpu.html, https://phoronix.com/news/harfbuzz-14.0-released).
  - Bằng sáng chế Slug đã vào public domain từ 2026-03-17.
- **Ranh giới chọn:**
  - **Atlas** khi: ppem thiết bị ≤ 128, transform tới màn hình chỉ là tịnh tiến (hoặc scale tĩnh đã nhân vào ppem),
    trục variable không animate.
  - **Slug** khi: ppem > 128; có xoay, nghiêng hay phối cảnh; scale đang animate; trục variable đang animate;
    canvas phóng to liên tục.
  - Slug không hint và không LCD (trên 48 px Chrome cũng không LCD). Nó vẫn tra bảng gamma để độ đậm khớp với chữ
    atlas ở ngay dưới ngưỡng.
- **Vì sao không Slug cho mọi thứ như makepad:**
  - Ở cỡ nhỏ, khớp Chrome cần coverage theo diện tích, hinting dọc, FIR LCD và bảng gamma trên mask. Slug ước lượng
    coverage bằng tia và không hint, nên lệch ở 11–16 px, đúng cỡ chữ UI của shadcn.
  - Đây là lý do chất lượng, không phải lý do tài nguyên.
- **Cài đặt:** tự viết bằng WGSL theo bài báo Slug và mã của makepad, không link `hb-gpu` (C).
  Dữ liệu đường cong và band vào storage buffer. Pipeline Slug build sẵn lúc khởi động như mọi pipeline khác.

---

## 7. Thiết kế đích: pipeline cụ thể

### 7.1 CPU (thread raster)

1. Parley shape → run gồm (font, `InstanceId`, ppem, vị trí glyph phân số).
2. Quyết định chế độ cho từng glyph: Atlas-Gray, Atlas-LCD, Color hay Slug (mục 2.7, 6.2).
3. Khi atlas trượt cache:
   - skrifa lấy outline với `HintingInstance` (nếu cần hint).
   - Dời theo `x_bin / 4` px. Phồng nét (macOS). Nghiêng tổng hợp nếu có.
   - Raster coverage theo diện tích, nonzero. Có thể dùng zeno trực tiếp hoặc vello_cpu. Với LCD thì raster ở ×3
     chiều ngang.
   - LCD: lọc FIR, ghi RGB(A).
4. Upload vùng bẩn vào trang atlas (multi-page). Mỗi trang LRU theo frame, không xoá cả trang.

### 7.2 Atlas

| Trang | Format | Nội dung |
| --- | --- | --- |
| mono | `R8Unorm` | coverage grayscale |
| lcd | `Rgba8Unorm` | coverage R, G, B (A = max, dùng cho alpha của target) |
| color | `Rgba8Unorm` premultiplied | emoji, icon |
| gamma | `R8Unorm` 256 × 8 | bảng preblend, sinh lúc khởi động hoặc khi cài đặt đổi |
| slug | storage buffer | đường cong bậc hai và band |

Mỗi loại có nhiều trang, kích thước cố định (ví dụ 2048²), như atlas của GPUI và kế hoạch multi-page trong
`AGENTS.md`.

### 7.3 Shader (một pipeline, dual-source khi có)

```wgsl
enable dual_source_blending;

struct FragOut {
    @location(0) @blend_src(0) color: vec4<f32>,
    @location(0) @blend_src(1) cover: vec4<f32>,
}

// Blend màu: src One, dst OneMinusSrc1. Blend alpha: One, OneMinusSrcAlpha.
// Primitive thường: cover = vec4(color.a), nên kết quả y hệt One, OneMinusSrcAlpha hiện nay.
// KIND_MONO: c = gamma(cov, lum(text.rgb)); color = premul(text) * c; cover = vec4(text.a * c).
// KIND_LCD:  c3 = vec3(gamma(cov.r, text.r), gamma(cov.g, text.g), gamma(cov.b, text.b));
//            nếu BGR thì đảo kênh; color = vec4(text.rgb * text.a * c3, text.a * max3(c3));
//            cover = vec4(text.a * c3, text.a * max3(c3)).
```

- Bản không dual-source là chính shader này, không có `@blend_src(1)`. Ở đó `KIND_LCD` không bao giờ được phát ra.
  Cả hai module build sẵn lúc khởi động. Chọn một lần theo device.
- Thứ tự vẽ một pipeline (ADR-0011) giữ nguyên: không phải đổi pipeline giữa chữ và nền như Zed.

### 7.4 Thay đổi cài đặt

- Khi chế độ AA, bố cục subpixel, gamma hay hinting đổi: dựng lại bảng gamma, xả atlas glyph, đánh dấu paint bẩn
  toàn cây.
- Đây là một "frame lạnh" đúng nghĩa, nên phép thử "tăng dần = dựng lại từ đầu" vẫn đúng.

---

## 8. Kế hoạch kiểm chứng với Chrome

1. **Trang mẫu text trong verdict**, cùng một HTML cho Chrome và cho `gui`:
   - Font: Inter, Geist Mono, fallback hệ thống (CJK, Ả Rập, Devanagari), emoji.
   - Cỡ 11, 12, 13, 14, 16, 20, 24, 32, 48, 49, 64, 96, 128, 129, 160 px. Có 48/49 và 128/129 để kiểm hai ngưỡng.
   - Weight 400, 500, 600, 700. Màu: chữ tối trên nền sáng, chữ sáng trên nền tối, muted, chữ màu trên nền màu.
   - Scale 1, 1.25, 1.5, 2.
2. **Chạy theo OS:**
   - macOS: máy dev.
   - Windows: runner Windows (DX12 WARP có dual-source).
   - Linux: lavapipe, với Chrome và một file fontconfig cố định (`rgba`, `hintstyle`, `lcdfilter`) để hai bên đọc
     cùng một cài đặt.
   - Ép tham số Chrome bằng `--force-device-scale-factor`. Ép tắt LCD bằng `--disable-lcd-text`.
3. **Số đo cho từng hàng mẫu**, ghi vào `verdict.json`:
   - Độ đậm mực: tổng coverage so với Chrome, sai lệch phần trăm.
   - Độ rộng nét đo trên profile ngang của chữ "l" và "H".
   - Viền màu: năng lượng |R − B| trên mask LCD.
   - ΔE OKLab trung bình và tối đa.
   - Vị trí glyph lệch tối đa (px).
4. **Duyệt bằng mắt:** ảnh cắt phóng 8× đặt cạnh nhau. Chỉ ghi `better.tsv` khi có lý do cụ thể người dùng thấy
   được.
5. **Test đơn vị:**
   - Bảng gamma khớp từng giá trị với thuật toán Skia trên vài bộ tham số mẫu.
   - Bộ lọc FIR bảo toàn tổng năng lượng.
   - Hai bộ toạ độ variable khác nhau cho ra hai mục atlas khác nhau.
   - Khi LCD tắt, ảnh của pipeline dual-source giống hệt pipeline thường.
   - Inter hint bằng `Auto` khác ảnh không hint ở 1x (chứng minh hinting thực sự chạy).
6. **Golden headless trên lavapipe** cho ba chế độ (gray, lcd-rgb, lcd-bgr). Đo footprint atlas và thời gian raster
   trước/sau bằng bench và stress.

---

## 9. Đụng độ với kế hoạch hiện tại

- **`docs/research-2026-11-21.md` §7.3 "Subpixel LCD: không làm".** Đổi thành: làm, trên Windows/Linux, theo cài
  đặt OS. Lý do: Chrome trên hai OS đó vẽ LCD, nên muốn khớp thì phải có. Lý do cũ (atlas ×3, nền trong suốt) được
  giải: atlas LCD là một trang riêng, và nền trong suốt chỉ xảy ra trong layer, nơi mình rơi về grayscale.
- **§7.3 "hiệu chỉnh contrast/gamma: không mặc định nhận hay bỏ".** Cụ thể hoá: mặc định là bảng Skia với tham số
  Chrome theo từng OS. Công thức của Zed là phương án thử.
- **§7.3 "hinting chỉ đáng cân nhắc ở 1x".** Giữ ý đó, nhưng chỉ rõ phải dùng `Engine::Auto` (vì Inter) và
  `Light`/metric tuyến tính.
- **ADR-0011 "glyph coverage vào trang một kênh, swash raster":**
  - Thêm trang LCD và trang gamma.
  - Raster chuyển sang skrifa + rasterizer của mình.
  - Blend state đổi sang dual-source.
  - Atlas chuyển sang nhiều trang + LRU, thay cho gấp đôi rồi xoá sạch.
  - Cần ADR mới thay phần này.
- **ADR-0005 (face Inter tĩnh theo opsz):** bị trục `opsz` lúc chạy thay thế (đã có trong kế hoạch Parley).
- **ADR-0006 (vẽ text ở vị trí phân số):** thêm một ngoại lệ có chủ đích. Ở Linux 1x có hint, gốc glyph làm tròn
  về pixel nguyên lúc vẽ, như Chrome. Layout vẫn phân số.
- **`AGENTS.md` (property tree, scroll chỉ composite lại; layer quyết định theo từng trường hợp):**
  - Scroll offset phải snap pixel thiết bị.
  - Một vùng scroll chỉ nên thành layer texture riêng khi nó có nền đục. Không thì chữ bên trong mất LCD.
  - Quy tắc này phải nằm trong logic quyết định layer.
- **CI dùng lavapipe:** cần xác nhận `DUAL_SOURCE_BLENDING` có trên lavapipe. Nếu không có, golden LCD chạy trên
  runner Windows (WARP).
- **`forbid(unsafe_code)`:** đọc cài đặt hệ thống phải qua crate có API an toàn (`winreg`, `x11rb`, `zbus`,
  `objc2-foundation`). Không gọi `SystemParametersInfoW` hay fontconfig trực tiếp.

---

## 10. Rủi ro

- **macOS không bao giờ giống CoreText từng pixel.** Phồng nét theo hằng số của Pathfinder đo trên High Sierra
  có thể đã lệch với macOS hiện tại.
  - Phương án dự phòng: raster bằng CoreText qua crate có API an toàn, dùng cùng khoá atlas. Bị bác lúc này vì làm
    mất tính xác định giữa các máy, thêm một đường mã cho mỗi OS, và phải dựng font CoreText từ blob kèm toạ độ
    variable.
  - Chỉ xét lại nếu verdict trên mac lệch vượt ngưỡng sau khi đã chỉnh tham số.
- **Windows:** Chrome raster bằng DirectWrite (chế độ natural symmetric, hinting riêng). skrifa `Light` + bảng Skia
  sẽ gần nhưng không trùng.
- **Cài đặt đọc sai hoặc thiếu:** Wayland không phải GNOME, portal thiếu key, màn hình OLED. Khi đó mặc định
  grayscale, không đoán là LCD.
- **Bộ nhớ:** trang LCD tốn 4 byte/pixel. 4 bin × nhiều instance variable làm atlas to ra. Cần LRU theo trang và đo
  footprint trong stress.
- **Ngưỡng Slug:** chữ ngay trên và ngay dưới 128 px phải đậm như nhau. Nếu Slug lệch độ đậm thì sẽ thấy "nhảy" khi
  animate qua ngưỡng. Kiểm bằng mẫu 128/129 px.
- **Parley phá API mỗi bản minor.** fontique chưa lộ tham số render của fontconfig (cần PR lên upstream).
- **Hiệu năng dual-source** trên một số GPU tích hợp cũ chưa được đo. Bench trước/sau khi bật.
