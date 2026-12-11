# GPU-QUICK r1, Codex review (copied by the orchestrator)

FAIL — two IMPORTANT findings reproduced on macOS.

[IMPORTANT] crates/gui/src/gpu/common.wgsl:236 — Gradient dithering can write RGB above alpha. A white gradient with
alpha 0.25/255 over a transparent background produced [1, 1, 1, 0] at pixel (0, 3). Clamp each dithered RGB channel
to [0, c.a] before applying coverage.

[IMPORTANT] crates/gui/src/gpu/frame.rs:2818 — Repeated captures bypass the 64 MiB layer budget. Resizing one effect
moves each previous texture into spare_layers, but only end_frame() runs eviction. Six standalone captures retained
72,810,496 bytes for one effect. Enforce the shared layer budget when a capture finishes, including early returns
after layer allocation.

[NIT] crates/gui/src/gpu/frame.rs:2341 — The comment claims a full window of memory traffic per present; describe the
guarantee and leave the saving unquantified.

Repros (run with `SHADCN_RS_AGENT=GPU-QUICK cargo test -p gui --features testing --test poc_gq_codex <name>`, file deleted):

```rust
use gui::{
    Bounds, Color,
    gpu::GpuRenderer,
    scene::{EffectNode, Gradient, Item, PixelRect, Renderer, Scene, State},
    text::Glyphs,
};

#[test]
fn gradient_keeps_zero_alpha_pixels_clear() {
    let white = Color { a: 0.25 / 255.0, ..Color::WHITE };
    let mut scene = Scene::new((4, 4), 1.0, Some(Color { a: 0.0, ..Color::BLACK }));
    scene.push(vec![Item::Gradient {
        bounds: Bounds { x: 0.0, y: 0.0, width: 4.0, height: 4.0 },
        radius: Default::default(),
        gradient: Gradient::Linear {
            start: (0.0, 0.0),
            end: (4.0, 0.0),
            stops: [(0.0, white), (1.0, white)].into(),
        },
    }]);
    let pixels = GpuRenderer::headless().unwrap()
        .capture(&scene, None, &mut Glyphs::for_os()).unwrap();
    assert_eq!(pixels.pixel(0, 3), Some([0, 0, 0, 0]));
}

#[test]
fn captures_bound_spare_bytes() {
    let mut gpu = GpuRenderer::headless().unwrap();
    let mut text = Glyphs::for_os();
    for side in (1408..=2048).step_by(128) {
        let mut scene = Scene::new((side, side), 1.0, None);
        let effect = scene.add_effect(EffectNode {
            opacity: 0.5,
            region: Some(PixelRect { x: 0, y: 0, width: side, height: side }),
            ..Default::default()
        });
        for color in [Color::BLACK, Color::WHITE] {
            scene.push_under(State { effect, ..Default::default() }, vec![Item::Rect {
                bounds: Bounds { x: 0.0, y: 0.0, width: side as f32, height: side as f32 },
                color,
            }]);
        }
        gpu.capture(&scene, None, &mut text).unwrap();
    }
    let held = gpu.held().layers;
    assert!(held.bytes <= 64 << 20, "{held:?}");
}
```

Output (exit 101 each): `left: Some([1, 1, 1, 0]) right: Some([0, 0, 0, 0])`; `Raster { count: 1, bytes: 72810496 }`.
