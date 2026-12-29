#include <metal_stdlib>
using namespace metal;

// The canvas and attachment are matching linear UNORM8. A half round trip
// preserves each channel. HDR and sRGB never enter these pipelines.
struct Pixel {
    half4 rgba [[color(0)]];
};

kernel void compose(imageblock<Pixel, imageblock_layout_implicit> tile,
                    texture2d<half, access::read> canvas [[texture(0)]],
                    ushort2 local [[thread_position_in_threadgroup]],
                    uint2 xy [[thread_position_in_grid]]) {
    if (xy.x < canvas.get_width() && xy.y < canvas.get_height()) {
        Pixel p;
        p.rgba = canvas.read(xy);
        tile.write(p, local);
    }
}
