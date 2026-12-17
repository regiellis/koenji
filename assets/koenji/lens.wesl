// The original's lens (`optics.ts`), last over the finished picture: straight lines bowed out by the
// square of the distance from the middle, the same in every direction, and the frame cropped in to
// hide the edges that pulls in. Bevy's `LensDistortion` weighs each direction by |x| + |y|, which
// bends a line sharply where it crosses the middle of the frame.

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

// Mirrors `Lens` in demos/koenji/src/lens.rs.
struct Lens {
    crop: f32,
    barrel: f32,
}

@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var picture_sampler: sampler;
@group(0) @binding(2) var<uniform> lens: Lens;

// The pass's sampler takes the nearest texel, so the warp blends its four itself, or edges step.
fn bilinear(uv: vec2<f32>) -> vec4<f32> {
    let size = vec2<f32>(textureDimensions(picture));
    let p = uv * size - 0.5;
    let base = floor(p);
    let f = p - base;
    let top = vec2<i32>(size) - 1;
    let a = clamp(vec2<i32>(base), vec2(0), top);
    let b = clamp(vec2<i32>(base) + 1, vec2(0), top);
    let row0 = mix(textureLoad(picture, a, 0), textureLoad(picture, vec2(b.x, a.y), 0), f.x);
    let row1 = mix(textureLoad(picture, vec2(a.x, b.y), 0), textureLoad(picture, b, 0), f.x);
    return mix(row0, row1, f.y);
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let centred = in.uv * 2.0 - 1.0;
    let warped = centred * (lens.crop + lens.barrel * dot(centred, centred));
    return bilinear(warped * 0.5 + 0.5);
}
