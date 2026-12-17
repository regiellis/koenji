// The plants are already in world space in the GLB. Shade::at in leaves.rs samples
// this wind for the ray-traced cutouts. Supply the previous bend to DLSS.
import bevy_pbr::{
    prepass::io::{Vertex, VertexOutput, decompress_vertex},
    render::{
        mesh_functions,
        view_transformations::position_world_to_clip,
    },
};

import bevy_render::globals::Globals;
// The deferred prepass binds the clock at 1 rather than the forward pass's 11.
@group(0) @binding(1) var<uniform> globals: Globals;

// Mirrors Crowns in leaves.rs. Only the atlas of low plants has a root-to-tip UV.
struct Crowns {
    corner: vec3<f32>,
    strength: f32,
    size: vec3<f32>,
    cell: f32,
    groundcover: u32,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var<uniform> crowns: Crowns;

fn bend(p: vec4<f32>, uv: vec2<f32>, t: f32) -> vec4<f32> {
    var flex = 0.026 * smoothstep(1.4, 6.0, p.y);
    if crowns.groundcover != 0u {
        // Each atlas tile spans half the UV height. Recover a local height
        // from 0 at the root to 1 at the tip. Squaring it keeps the lower
        // half of a blade relatively stiff (only 25% flex at the midpoint).
        let tip = fract(uv.y * 2.0);
        let blade = uv.x > 0.5 && uv.y < 0.5;
        flex = tip * tip * select(0.009, 0.031, blade);
    }
    // Project each position onto the wind direction. Subtract that offset
    // from time so a gust travels across the platform. The faster second
    // wave varies with height, keeping stacked branches out of lockstep.
    let wave = dot(p.xz, vec2(0.47, 0.8));
    let breeze = sin(1.7 * t - wave) + 0.34 * sin(3.86 * t - 2.41 * wave + p.y);
    let lean = flex * breeze;
    return p + vec4(lean, -lean * lean, lean * 0.47, 0.0);
}

@vertex
fn vertex(input: Vertex) -> VertexOutput {
    let id = input.instance_index;
    let v = decompress_vertex(input, id);
    let model = mesh_functions::get_world_from_local(id);
    let p = mesh_functions::mesh_position_local_to_world(model, vec4(v.position, 1.0));
    var out: VertexOutput;
    out.world_position = bend(p, v.uv, globals.time);
    out.position = position_world_to_clip(out.world_position.xyz);
    out.uv = v.uv;
    out.world_normal = mesh_functions::mesh_normal_local_to_world(v.normal, id);
@if(VERTEX_TANGENTS)
    out.world_tangent = mesh_functions::mesh_tangent_local_to_world(model, v.tangent, id);
@if(MOTION_VECTOR_PREPASS)
    // DLSS follows pixels from the previous frame. With a stationary mesh
    // transform it would miss the motion we added in this shader, so evaluate
    // the same bend one frame earlier from the original, undeformed point.
    out.previous_world_position = bend(p, v.uv, globals.time - globals.delta_time);
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = id;
    return out;
}
