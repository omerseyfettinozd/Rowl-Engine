// Textured/tinted quads in the 1920x1080 design space, letterboxed to the
// surface by the view uniform. radius >= 0 draws a rounded rect (SDF with
// fwidth AA, corner radius in the shader); radius < 0 is a plain textured
// quad (background, sprites, glyphs).
struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) dpos: vec2<f32>,
    @location(3) rect: vec4<f32>,
    @location(4) radius: f32,
};

struct View {
    params: vec4<f32>,
};

@group(0) @binding(2) var<uniform> view: View;

@vertex
fn vs_main(
    @location(0) pos: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) rect: vec4<f32>,
    @location(4) radius: f32,
) -> VsOut {
    var o: VsOut;
    o.pos = vec4<f32>(
        pos.x * view.params.x + view.params.z,
        view.params.w - pos.y * view.params.y,
        0.0, 1.0,
    );
    o.uv = uv;
    o.color = color;
    o.dpos = pos;
    o.rect = rect;
    o.radius = radius;
    return o;
}

@group(0) @binding(0) var tex: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;

@fragment
fn fs_main(i: VsOut) -> @location(0) vec4<f32> {
    let texel = textureSample(tex, samp, i.uv);
    if i.radius < 0.0 {
        return texel * i.color;
    }
    let half_size = i.rect.zw * 0.5;
    let center = i.rect.xy + half_size;
    let q = abs(i.dpos - center) - half_size + i.radius;
    let d = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - i.radius;
    let aa = fwidth(d) + 0.001;
    let a = 1.0 - smoothstep(-aa, aa, d);
    if a <= 0.0 {
        discard;
    }
    return texel * vec4<f32>(i.color.rgb, i.color.a * a);
}
