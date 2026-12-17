// The crossing between the years, after the original's `createTimeFrontTSL`. A front reaches the
// skyline first and then runs down the platform, burning orange at its edge and bending the picture
// as it passes. One side of it is a still of the year being left; the other is the live view.

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

// Mirrors `Front` in demos/koenji/src/film.rs.
struct Front {
    /// 0 in 2026, 1 in 2126.
    age: f32,
    /// Seconds, for the front's ragged edge to move.
    seconds: f32,
    /// Width over height.
    aspect: f32,
    /// The camera's near plane, in metres: depth is near over distance.
    near: f32,
    /// 1 when the still is of 2126 and the live view of 2026, 0 the other way about.
    still_is_ruins: f32,
}

@group(0) @binding(0) var live: texture_2d<f32>;
@group(0) @binding(1) var pictures: sampler;
@group(0) @binding(2) var live_depth: texture_depth_2d;
@group(0) @binding(3) var<uniform> front: Front;
@group(0) @binding(4) var still: texture_2d<f32>;
@group(0) @binding(5) var still_distance: texture_2d<f32>;
@group(0) @binding(6) var erosion: texture_2d<f32>;
@group(0) @binding(7) var erosion_sampler: sampler;

/// Metres from the eye to what a pixel shows. The sky is far.
fn distance_at(depth: f32) -> f32 {
    return select(front.near / depth, 1e4, depth <= 0.0);
}

struct Still {
    @location(0) colour: vec4<f32>,
    @location(1) distance: vec4<f32>,
}

/// Keeps the picture as it is and how far away each pixel of it is.
@fragment
fn capture(in: FullscreenVertexOutput) -> Still {
    let texel = vec2<i32>(in.position.xy);
    let depth = textureLoad(live_depth, texel, 0);
    return Still(textureLoad(live, texel, 0), vec4(distance_at(depth), 0.0, 0.0, 1.0));
}

fn noise(at: vec2<f32>) -> f32 {
    return textureSample(erosion, erosion_sampler, at).r;
}

@fragment
fn sweep(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let st = in.uv;
    let texel = vec2<i32>(in.position.xy);
    let near_live = distance_at(textureLoad(live_depth, texel, 0));
    let near_still = textureLoad(still_distance, texel, 0).r;
    let u = (st - 0.5) * vec2(front.aspect, 1.0);
    let t = front.seconds;
    // Whatever is nearer in either year: foreground rubble and leaves catch the same advancing
    // edge as the intact surfaces they stand for.
    let terrain = max(0.0, min(near_live, near_still));
    let far_field = 1.0 - exp(-0.117 * terrain);
    let d = length(u);
    let local = noise(u * 0.59 + vec2(t * 0.04, t * 0.012));
    let edge = noise(u * 2.8 - vec2(t * 0.02, t * 0.1));
    let travel = mix(-0.28, 1.31, front.age);
    let span = (1.0 - far_field) * 0.72 + d * 0.18 + (local - 0.5) * 0.22 + (edge - 0.5) * 0.085
        + 0.045;
    let x = travel - span;
    // How much of 2126 shows here.
    let f = smoothstep(-0.145, 0.145, x);
    let glow = exp(-16.0 * abs(x));
    let rim = exp(-66.0 * abs(x));
    let shift = (vec2(0.5) - st) * (glow * 0.041 + rim * 0.018) * (local + 0.8);

    let still_is_ruins = front.still_is_ruins > 0.5;
    let still_here = textureSampleLevel(still, pictures, st, 0.0).rgb;
    let live_here = textureSampleLevel(live, pictures, st, 0.0).rgb;
    let present = select(still_here, live_here, still_is_ruins);
    let ruins = select(live_here, still_here, still_is_ruins);
    let bent_present = select(
        textureSampleLevel(still, pictures, st + shift, 0.0).rgb,
        textureSampleLevel(live, pictures, st + shift, 0.0).rgb,
        still_is_ruins,
    );
    let bent_ruins = select(
        textureSampleLevel(live, pictures, st - shift, 0.0).rgb,
        textureSampleLevel(still, pictures, st - shift, 0.0).rgb,
        still_is_ruins,
    );
    var c = mix(bent_present, bent_ruins, f);
    // The years bleed into each other's colour at the edge, and it burns.
    c.r = mix(c.r, present.r, glow * 0.43 * (1.0 - f));
    c.b = mix(c.b, ruins.b, glow * 0.43 * f);
    c += vec3(1.0, 0.68, 0.27) * (glow * 0.41 + rim * 0.51) * (0.22 + edge * 0.8);
    c += vec3(0.055, 0.081, 0.093) * sin(front.age * 3.14159265) * (local + 0.65);
    return vec4(max(c, vec3(0.0)), 1.0);
}
