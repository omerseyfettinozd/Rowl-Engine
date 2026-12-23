struct Corner {
    @builtin(position) place: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
};

@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var smooth_sampler: sampler;

@vertex
fn corner(
    @location(0) place: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
) -> Corner {
    return Corner(vec4<f32>(place, 0.0, 1.0), uv, color);
}

@fragment
fn pixel(in: Corner) -> @location(0) vec4<f32> {
    return textureSample(image, smooth_sampler, in.uv) * in.color;
}
