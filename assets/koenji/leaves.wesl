// Leaves and grass in 2126. Each faces the summer sun whichever side is seen (the bake sets that),
// but Solari shades a face seen from behind at a grazing angle, where Fresnel takes all the
// diffuse light and the leaf goes black. So a face seen from behind is turned toward the viewer
// as far as it must be, and no further, keeping as much of its lean to the sun as it can.
//
// The cards cast no shade on one another, so a crown would be lit evenly through, like a cut-out.
// `density` counts the cards around each point (demos/koenji/src/leaves.rs): a leaf is lit as the
// outside of its crown faces there, the deeper in the darker it is, and the colour wanders a little
// from clump to clump, as no two parts of a tree are the same green.

import bevy_pbr::render::{
    pbr_functions::alpha_discard,
    pbr_fragment::pbr_input_from_standard_material,
};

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

// Mirrors `Crowns` in demos/koenji/src/leaves.rs.
struct Crowns {
    corner: vec3<f32>,
    strength: f32,
    size: vec3<f32>,
    cell: f32,
    groundcover: u32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var density: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var density_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var<uniform> crowns: Crowns;

/// The least a leaf faces whoever looks at it, as the cosine of the angle.
const FACING: f32 = 0.35;
/// How much of its colour a leaf keeps. The original paints its leaves a brighter, purer green
/// than real foliage, which is dark and greyed.
const SATURATION: f32 = 0.82;
const ALBEDO: f32 = 0.95;
/// How far a leaf in a crown turns to face out of it.
const ROUNDING: f32 = 0.65;
/// What a leaf deep in a crown keeps of its light, from the shade of the leaves round it.
const DEEP: f32 = 0.38;
/// How far the colour wanders, in brightness and toward yellow or blue.
const WANDER: f32 = 0.16;
const TINT: f32 = 0.06;

fn toward(normal: vec3<f32>, view: vec3<f32>) -> vec3<f32> {
    let facing = dot(normal, view);
    return select(normal, normalize(normal + view * (FACING - facing)), facing < FACING);
}

fn count(at: vec3<f32>) -> f32 {
    return textureSampleLevel(density, density_sampler, (at - crowns.corner) / crowns.size, 0.0).r;
}

fn hash(p: vec3<f32>) -> f32 {
    return fract(sin(dot(p, vec3(127.1, 311.7, 74.7))) * 43758.547);
}

/// Smooth noise from -1 to 1, about one change a metre.
fn wander(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let x00 = mix(hash(i), hash(i + vec3(1.0, 0.0, 0.0)), u.x);
    let x10 = mix(hash(i + vec3(0.0, 1.0, 0.0)), hash(i + vec3(1.0, 1.0, 0.0)), u.x);
    let x01 = mix(hash(i + vec3(0.0, 0.0, 1.0)), hash(i + vec3(1.0, 0.0, 1.0)), u.x);
    let x11 = mix(hash(i + vec3(0.0, 1.0, 1.0)), hash(i + vec3(1.0, 1.0, 1.0)), u.x);
    return mix(mix(x00, x10, u.y), mix(x01, x11, u.y), u.z) * 2.0 - 1.0;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var vertex = in;
    var pbr_input = pbr_input_from_standard_material(vertex, is_front);
    pbr_input.material.base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color,
    );
    let at = pbr_input.world_position.xyz;
    var colour = pbr_input.material.base_color.rgb;
    let grey = vec3(dot(colour, vec3(0.2126, 0.7152, 0.0722)));
    colour = mix(grey, colour, SATURATION) * ALBEDO;

    // The lower half of a grass tuft sees little of the sky through its neighbours.
    if crowns.groundcover != 0u && in.uv.x > 0.5 && in.uv.y < 0.5 {
        let tip = smoothstep(0.0, 0.36, in.uv.y);
        colour *= mix(vec3(0.41, 0.37, 0.28), vec3(1.03, 0.93, 0.9), tip);
    }
    var normal = pbr_input.N;
    if crowns.strength > 0.0 {
        let full = count(at);
        let step = crowns.cell * 1.5;
        let slope = vec3(
            count(at + vec3(step, 0.0, 0.0)) - count(at - vec3(step, 0.0, 0.0)),
            count(at + vec3(0.0, step, 0.0)) - count(at - vec3(0.0, step, 0.0)),
            count(at + vec3(0.0, 0.0, step)) - count(at - vec3(0.0, 0.0, step)),
        );
        // Only where there is a crown to speak of, and an outside to it.
        let in_crown = smoothstep(0.12, 0.45, full) * smoothstep(0.01, 0.06, length(slope));
        let outward = -slope / max(length(slope), 1e-4);
        normal = normalize(mix(normal, outward, ROUNDING * in_crown * crowns.strength));
        // Deep only where there are leaves further in as well: ivy on a pillar is a thin skin, and
        // the outermost leaves of a crown see the sky.
        let inner = count(at - outward * step);
        let depth = smoothstep(0.35, 0.95, min(full, inner)) * in_crown * crowns.strength;
        colour *= mix(1.0, DEEP, depth);
    }
    let clump = wander(at * 0.9);
    let hue = wander(at * 0.45 + vec3(17.0));
    colour *= 1.0 + WANDER * clump;
    colour *= vec3(1.0 + TINT * hue, 1.0, 1.0 - TINT * hue * 1.5);
    pbr_input.material.base_color = vec4(colour, pbr_input.material.base_color.a);

    pbr_input.N = toward(normal, pbr_input.V);
    pbr_input.world_normal = toward(normal, pbr_input.V);
    vertex.world_normal = pbr_input.world_normal;

@if(PREPASS_PIPELINE)
    let out = deferred_output(vertex, pbr_input);
@if(!PREPASS_PIPELINE)
    var out: FragmentOutput;
@if(!PREPASS_PIPELINE)
    out.color = main_pass_post_lighting_processing(pbr_input, apply_pbr_lighting(pbr_input));
    return out;
}
