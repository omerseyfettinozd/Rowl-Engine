struct Corner {
    @builtin(position) place: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) from_middle: vec2<f32>,
    @location(3) half_size: vec2<f32>,
    @location(4) shape: vec2<f32>,
};

@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var smooth_sampler: sampler;

@vertex
fn corner(
    @location(0) place: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) from_middle: vec2<f32>,
    @location(4) half_size: vec2<f32>,
    @location(5) shape: vec2<f32>,
) -> Corner {
    return Corner(vec4<f32>(place, 0.0, 1.0), uv, color, from_middle, half_size, shape);
}

// How much of a pixel is inside of a rounded rectangle, or of the ring along its edge.
fn covered(in: Corner) -> f32 {
    let radius = clamp(in.shape.x, 0.0, min(in.half_size.x, in.half_size.y));
    let ring = in.shape.y;
    let beyond = abs(in.from_middle) - in.half_size + radius;
    // Distance from the edge, less than 0 inside.
    let edge = length(max(beyond, vec2<f32>(0.0))) + min(max(beyond.x, beyond.y), 0.0) - radius;
    // The size of a pixel. It is that of a place, not of `edge`: that one bends at the corners, and
    // there each graphics card measures it in its own way.
    let place = in.from_middle.x;
    let pixel = max(length(vec2<f32>(dpdx(place), dpdy(place))), 0.000001);
    let outer = clamp(0.5 - edge / pixel, 0.0, 1.0);
    let inner = clamp(0.5 - (edge + ring) / pixel, 0.0, 1.0);
    let part = select(outer, outer - inner, ring > 0.0);
    return select(1.0, part, radius > 0.0 || ring > 0.0);
}

@fragment
fn pixel(in: Corner) -> @location(0) vec4<f32> {
    return textureSample(image, smooth_sampler, in.uv) * in.color * covered(in);
}
