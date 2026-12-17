// The air between the eye and the station: thin evening haze that the sun reaches only where a ray
// to it is clear. Output is premultiplied: light added in rgb, light removed in alpha.

import demo_kit::scene::is_clear;
import bevy_pbr::{
    prepass::utils::prepass_depth,
    render::{
        forward_io::{Vertex, decompress_vertex},
        mesh_view_bindings::{globals, view},
        view_transformations::{frag_coord_to_uv, position_ndc_to_world, uv_to_ndc},
    },
};

// Mirrors `Air` in demos/koenji/src/air.rs.
struct Air {
    to_sun: vec3<f32>,
    haze: f32,
    sunlight: vec3<f32>,
    luminance: f32,
    dust: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> air: Air;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var sky_map: texture_cube<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var sky_sampler: sampler;

const PI: f32 = 3.14159265;

/// How much light turns by an angle. Haze sends most of it on almost straight.
fn phase(cosine: f32, g: f32) -> f32 {
    return (1.0 - g * g) / (4.0 * PI * pow(1.0 + g * g - 2.0 * g * cosine, 1.5));
}

/// Light removed per metre. The haze lies over the streets, 7.5 m below the platform. In 2126 dust
/// and pollen hang about the platform too, under the height of the trees and near the eye: further
/// down the track the haze carries on alone, so the shafts stay those close by.
fn density(height: f32, distance: f32) -> vec2<f32> {
    let haze = 0.0012 * air.haze * exp(-max(height + 7.5, 0.0) / 40.0);
    // Concentrate the extra scattering around the broken roof. Let distant
    // shafts fall away before they turn into a grey veil across the tracks.
    let local = 1.0 + 0.55 * (1.0 - smoothstep(4.0, 22.0, distance));
    let dust = air.dust * local * (1.0 - smoothstep(6.0, 16.0, height)) * exp(-distance / 36.0);
    return vec2(haze, dust);
}

/// How much of the sky the dust sees. It hangs under the roof and the trees, which hide most of it,
/// so the sun's shafts stand out against the shade around them.
const SKY_UNDER_COVER: f32 = 0.15;

@vertex
fn vertex(compressed: Vertex) -> @builtin(position) vec4<f32> {
    let in = decompress_vertex(compressed, compressed.instance_index);
    return vec4(in.position.xy, 1.0, 1.0);
}

@fragment
fn fragment(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    const STEPS: i32 = 8;
    const REACH: f32 = 600.0;
    let origin = view.world_position;
    let depth = prepass_depth(position, 0u);
    let behind = position_ndc_to_world(vec3(uv_to_ndc(frag_coord_to_uv(position.xy)), max(depth, 1e-6)));
    let ray = normalize(behind - origin);
    var reach = REACH;
    if depth > 0.0 { reach = min(reach, distance(behind, origin)); }

    // A different start in each pixel and frame turns banding into grain the denoiser removes.
    let pixel = position.xy + 5.588238 * f32(globals.frame_count % 64u);
    let start = fract(52.9829189 * fract(dot(pixel, vec2(0.06711056, 0.00583715))));

    // The sky lights the haze from every side, and from ahead a little more.
    let ahead = normalize(vec3(ray.x, 0.45, ray.z)) * vec3(1.0, 1.0, -1.0);
    let skylight = textureSampleLevel(sky_map, sky_sampler, ahead, 6.0).rgb * 0.8;
    let toward = dot(ray, air.to_sun);
    let sun_in_haze = mix(phase(toward, 0.2), phase(toward, 0.76), 0.6);
    // The phase function says how much sunlight scatters towards the eye.
    // At g = 0 all directions are equal. The 0.04 term keeps shafts visible
    // with the sun behind us. The 0.50 term favours looking towards the sun.
    let sun_in_dust = mix(phase(toward, 0.50), phase(toward, 0.04), 0.65)
        * vec3(1.54, 1.40, 1.23);

    var light = vec3(0.0);
    var through = 1.0;
    var before = 0.0;
    // One ray to the sun stands for every step, from a step picked by how much light it would add.
    // Twenty rays cost half the frame rate, and after the denoiser looked the same.
    var sunlit = vec2(0.0);
    var picked = origin;
    var chance = fract(52.9829189 * fract(dot(pixel.yx + 31.7, vec2(0.06711056, 0.00583715))));
    for (var i = 0; i < STEPS; i++) {
        // Squaring the step fraction spends more samples close to the camera.
        // For an opaque surface, the last step stops at its depth, so dust
        // behind a vending machine cannot brighten its front.
        let after = reach * pow(f32(i + 1) / f32(STEPS), 2.0);
        let at = origin + ray * mix(before, after, start);
        let air_here = density(at.y, mix(before, after, start));
        let thickness = air_here.x + air_here.y;
        // Beer-Lambert attenuation. 'kept' is the fraction that crosses this
        // step. 'through' already accounts for all the steps nearer the eye.
        let kept = exp(-thickness * (after - before));
        let share = through * (1.0 - kept);
        light += share * skylight * (air_here.x + SKY_UNDER_COVER * air_here.y) / max(thickness, 1e-9);
        sunlit += share * air_here / max(thickness, 1e-9);
        // Weighted reservoir sampling keeps one candidate for the shadow ray.
        // A step contributing 2 of the 10 units seen so far replaces the
        // candidate with probability 2/10. Remap the random number within the
        // chosen interval so the next step can reuse it as a uniform draw.
        let odds = share / max(sunlit.x + sunlit.y, 1e-9);
        if chance < odds {
            picked = at;
            chance /= odds;
        } else {
            chance = (chance - odds) / max(1.0 - odds, 1e-6);
        }
        through *= kept;
        before = after;
    }
    let sun = air.sunlight * (sunlit.x * sun_in_haze + sunlit.y * sun_in_dust);
    light += sun * f32(is_clear(picked, air.to_sun, 400.0));
    return vec4(light * air.luminance * view.exposure, 1.0 - through);
}
