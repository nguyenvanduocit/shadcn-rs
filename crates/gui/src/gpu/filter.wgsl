// Colour filters operate on premultiplied channels and clamp to alpha.
fn filtered(px: vec4<f32>, kind: f32, amount: f32) -> vec4<f32> {
    var rgb = px.rgb;
    if (kind == 1.0) {
        rgb = rgb * amount;
    } else if (kind == 2.0) {
        let lum = 0.2126 * rgb.r + 0.7152 * rgb.g + 0.0722 * rgb.b;
        rgb = rgb + (vec3<f32>(lum) - rgb) * amount;
    } else {
        return px;
    }
    return vec4<f32>(clamp(rgb, vec3<f32>(0.0), vec3<f32>(px.a)), px.a);
}
