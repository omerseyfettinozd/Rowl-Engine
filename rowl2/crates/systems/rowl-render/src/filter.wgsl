struct Glass {
    // From one point that is looked at to the next.
    step: vec2<f32>,
    // How far everything is spread. Less than 0 makes the picture smaller, 0 leaves it as it is.
    sigma: f32,
    // The colours are changed in the last pass only.
    last: f32,
    // The part of the image that holds the picture; what is around it stays out.
    low: vec2<f32>,
    high: vec2<f32>,
    // Gray, sepia, brightness, contrast.
    tone: vec4<f32>,
};

struct Corner {
    @builtin(position) place: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var smooth_sampler: sampler;
@group(1) @binding(0) var<uniform> glass: Glass;

@vertex
fn corner(@builtin(vertex_index) index: u32) -> Corner {
    // One triangle that is larger than the target.
    let at = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return Corner(vec4<f32>(at.x * 2.0 - 1.0, 1.0 - at.y * 2.0, 0.0, 1.0), at);
}

fn look(uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(image, smooth_sampler, clamp(uv, glass.low, glass.high), 0.0).rgb;
}

@fragment
fn pixel(in: Corner) -> @location(0) vec4<f32> {
    var color = look(in.uv);
    if glass.sigma > 0.0 {
        var weights = 1.0;
        for (var at = 1; at <= 12; at++) {
            let far = f32(at);
            let weight = exp(-0.5 * far * far / (glass.sigma * glass.sigma));
            let aside = glass.step * far;
            color += (look(in.uv + aside) + look(in.uv - aside)) * weight;
            weights += 2.0 * weight;
        }
        color /= weights;
    }
    if glass.sigma < 0.0 {
        // Four points, so that nothing moves aside when a side cannot be halved.
        let up = vec2<f32>(glass.step.x, -glass.step.y);
        color = look(in.uv + glass.step) + look(in.uv - glass.step);
        color = (color + look(in.uv + up) + look(in.uv - up)) / 4.0;
    }
    if glass.last > 0.0 {
        let gray = dot(color, vec3<f32>(0.299, 0.587, 0.114));
        color = mix(color, vec3<f32>(gray), glass.tone.x);
        let old = vec3<f32>(
            dot(color, vec3<f32>(0.393, 0.769, 0.189)),
            dot(color, vec3<f32>(0.349, 0.686, 0.168)),
            dot(color, vec3<f32>(0.272, 0.534, 0.131)),
        );
        color = mix(color, min(old, vec3<f32>(1.0)), glass.tone.y);
        color = (color * glass.tone.z - 0.5) * glass.tone.w + 0.5;
    }
    return vec4<f32>(clamp(color, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
