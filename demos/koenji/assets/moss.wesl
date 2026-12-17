// A century of weather, after the original's `agedSurfaceTSL`, over the grime of `demo_kit::soil`. On the paving: a carpet of moss and
// rotted leaves wherever the weather lingered, thickest at the edges and around the puddles, kept
// off the puddles themselves, and cracks running through it. On everything else: moss where the
// weather lingered longest, more near the ground and on what faces the sky.
//
// Everything is placed in world space, as the original places it, so nothing repeats from one
// slab or post to the next.

import bevy_pbr::render::{
    pbr_functions::alpha_discard,
    pbr_fragment::pbr_input_from_standard_material,
};
import demo_kit::soil::soil;

@if(PREPASS_PIPELINE)
import bevy_pbr::{
    prepass::io::{VertexOutput, FragmentOutput},
    deferred::functions::deferred_output,
};
@else
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

// Mirrors `Growth` in demos/koenji/src/moss.rs.
struct Growth {
    paving: f32,
    wreck: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> growth: Growth;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var decay: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var decay_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var moss: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var moss_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(105) var litter: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(106) var litter_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(107) var bank: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(108) var bank_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(109) var grit: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(110) var grit_sampler: sampler;

fn weather(at: vec2<f32>) -> vec4<f32> {
    return textureSample(decay, decay_sampler, at);
}

/// How far a point of the platform is inside a puddle, in metres, as water.wesl reads it.
fn margin(at: vec2<f32>) -> f32 {
    let uv = at / vec2(8.5, 108.0) + 0.5;
    let inside = (textureSample(bank, bank_sampler, uv).r - 0.5) * 1.244;
    return select(inside, -0.62, abs(at.x) > 4.25 || abs(at.y) > 54.0);
}

struct Aged {
    color: vec3<f32>,
    /// How much moss covers the point, from 0 to 1.
    cover: f32,
    /// Height of what has grown over the surface, in metres, for its shading.
    relief: f32,
}

fn age(position: vec3<f32>, normal: vec3<f32>, original: vec3<f32>) -> Aged {
    let facing = abs(normal);
    // Walls take the weather side on; floors and the tops of things from above.
    let side = select(vec2(position.x, -position.y), vec2(position.z, -position.y), facing.x > 0.7);
    let q = select(side, position.xz, facing.y > 0.68);
    let stain = weather(q * 0.143).r;
    let detail = weather(q * 0.851).rgb;
    let runs = weather(q * vec2(2.64, 0.149)).r;
    let grain = textureSample(grit, grit_sampler, q * 0.7).r;
    let seam = weather(q * 0.151).g;
    // Clumps dry to olive on the high spots. Keep the fine mottling of the scan.
    let scanned = textureSample(moss, moss_sampler, q * 0.39).rgb;
    let tuft = weather(q * 3.17).r;
    let dry = smoothstep(0.24, 0.81, stain * 0.5 + detail.r * 0.34 + tuft * 0.16);
    let velvet = mix(vec3(0.038, 0.079, 0.024), vec3(0.147, 0.155, 0.048), dry);
    let green = mix(scanned * vec3(0.90, 1.02, 0.90), velvet, 0.47)
        * (0.32 + 0.68 * tuft + 0.52 * detail.r + 1.1 * grain);

    if growth.paving > 0.5 {
        let edge = abs(position.x);
        // Soil gathers against the platform's edges and around the puddles.
        let banks = 1.0 - smoothstep(0.21, 1.23, min(edge, abs(edge - 3.86)));
        let shore = margin(q);
        let rim = 1.0 - smoothstep(0.015, 0.35, abs(shore));
        let soil = stain * 0.50 + detail.r * 0.42 + grain * 0.69 + banks * 0.25 + rim * 0.31
            + (tuft - 0.5) * 0.36 + seam * 0.10;
        // Fade growth into the water so the shore does not end in a hard line.
        let pool = smoothstep(-0.022, 0.091, shore);
        let cover = smoothstep(0.623, 0.851, soil) * (1.0 - 0.81 * pool);
        let duff = textureSample(litter, litter_sampler, q * 0.364).rgb;
        let ground = mix(green, duff, smoothstep(0.53, 0.88, stain) * 0.56) * (1.0 - 0.36 * rim);
        // Bare paving bleaches where the weather wore it.
        let bare = original * 1.27 * (0.57 + detail.r);
        // Use the same fracture mask for colour and relief. Otherwise a crack
        // hidden under a tuft would still leave a sharp groove in the lighting.
        let fracture = seam * (1.0 - 0.76 * cover) * smoothstep(0.10, 0.59, detail.r);
        let color = mix(bare * (1.0 - 0.28 * rim), ground, cover) * (1.0 - fracture * 0.76);
        let relief = (grain * 0.002 + detail.r * 0.0014 + cover * (0.003 + 0.006 * tuft)
            + dot(color, vec3(0.3, 0.62, 0.08)) * 0.006 - fracture * 0.006) * (1.0 - pool * 0.7);
        return Aged(color, cover, relief);
    }

    let low = 1.0 - smoothstep(0.05, 0.89, abs(position.y));
    let up = step(0.68, normal.y);
    let lingering = stain * 0.58 + detail.r * 0.35 + runs * 0.26 + detail.b * 0.076 + 0.052 + grain * 0.63;
    let cover = smoothstep(0.92, 1.21, lingering + low * 0.348 + up * 0.141) * 0.94;
    let relief = grain * 0.002 + detail.r * 0.0014 - seam * 0.002 + cover * 0.004;
    var paint = original;
    var flake = 0.0;
    if growth.wreck > 0.5 {
        // Flaky edges and thin runs follow the corroded parts of the original panel.
        let oxide = 1.0 - smoothstep(0.035, 0.43, original.g);
        flake = smoothstep(0.62, 1.12, oxide * 0.68 + grain + runs * 0.35 + tuft * 0.31);
        paint = mix(original, vec3(0.115, 0.036, 0.014) * (0.28 + 1.34 * tuft), flake * 0.76);
    }
    return Aged(mix(paint, green, cover), cover, relief - flake * 0.0018);
}

/// Tilts the normal with the slope of what has grown over the surface, measured on screen.
fn raise(normal: vec3<f32>, position: vec3<f32>, relief: f32) -> vec3<f32> {
    let sx = dpdx(position);
    let sy = dpdy(position);
    let rx = cross(sy, normal);
    let ry = cross(normal, sx);
    let det = dot(sx, rx);
    let slope = sign(det) * (rx * dpdx(relief) + ry * dpdy(relief));
    return normalize(normal - slope / max(abs(det), 1e-6));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    pbr_input.material.base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color,
    );

    // The grime of the years before the moss, under it. The paving's own carpet covers its floor.
    let soiled = soil(
        in.world_position.xyz,
        normalize(in.world_normal),
        pbr_input.material.base_color.rgb,
        pbr_input.material.perceptual_roughness,
    );
    let under = mix(soiled.color, pbr_input.material.base_color.rgb, growth.paving);
    pbr_input.material.perceptual_roughness = mix(soiled.roughness, pbr_input.material.perceptual_roughness, growth.paving);
    let aged = age(in.world_position.xyz, normalize(in.world_normal), under);
    pbr_input.material.base_color = vec4(aged.color, pbr_input.material.base_color.a);
    // Moss is matt, and hides the metal under it.
    pbr_input.material.perceptual_roughness = mix(pbr_input.material.perceptual_roughness, 0.9, aged.cover);
    pbr_input.material.metallic *= 1.0 - aged.cover;
    pbr_input.N = raise(pbr_input.N, in.world_position.xyz, aged.relief);

@if(PREPASS_PIPELINE)
    let out = deferred_output(in, pbr_input);
@if(!PREPASS_PIPELINE)
    var out: FragmentOutput;
@if(!PREPASS_PIPELINE)
    out.color = main_pass_post_lighting_processing(pbr_input, apply_pbr_lighting(pbr_input));
    return out;
}
