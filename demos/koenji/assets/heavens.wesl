// Paints the evening, or the black hole in it, into the sky that everything in the station mirrors
// and is lit by.

import super::hole::{Hole, dark_sky, follow, shock};

@group(0) @binding(0) var<uniform> hole: Hole;
@group(0) @binding(1) var evening: texture_cube<f32>;
@group(0) @binding(2) var evening_sampler: sampler;
@group(0) @binding(3) var larger: texture_2d_array<f32>;
@group(0) @binding(4) var painted: texture_storage_2d_array<rgba16float, write>;

/// The direction through a texel, as `texel_direction` in demo_kit's sky.rs.
fn through_texel(face: u32, u: f32, v: f32) -> vec3<f32> {
    var ray = vec3(-u, -v, -1.0);
    switch face {
        case 0u { ray = vec3(1.0, -v, -u); }
        case 1u { ray = vec3(-1.0, -v, u); }
        case 2u { ray = vec3(u, 1.0, v); }
        case 3u { ray = vec3(u, -1.0, -v); }
        case 4u { ray = vec3(u, -v, 1.0); }
        default {}
    }
    return normalize(ray * vec3(1.0, 1.0, -1.0));
}

@compute @workgroup_size(8, 8, 1)
fn paint(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(painted);
    let at = (vec2<f32>(id.xy) + 0.5) / vec2<f32>(size) * 2.0 - 1.0;
    let ray = through_texel(id.z, at.x, at.y);
    let path = follow(ray, hole);
    let sky = textureSampleLevel(evening, evening_sampler, path.from_sky * vec3(1.0, 1.0, -1.0), 0.0).rgb;
    let light = path.light + path.through * dark_sky(path.from_sky, sky, hole, false) + shock(ray, hole);
    textureStore(painted, id.xy, id.z, vec4(light, 1.0));
}

@compute @workgroup_size(8, 8, 1)
fn shrink(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= textureDimensions(painted)) { return; }
    let from_texel = id.xy * 2u;
    var sum = vec4(0.0);
    for (var i = 0u; i < 4u; i++) {
        sum += textureLoad(larger, from_texel + vec2(i & 1u, i >> 1u), id.z, 0);
    }
    textureStore(painted, id.xy, id.z, sum / 4.0);
}
