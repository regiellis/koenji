// The sky with a black hole in it, as the eye sees it: sharper than the copy the station mirrors.

import super::hole::{Hole, dark_sky, follow, shock};
import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    mesh_view_bindings::view,
    view_transformations::{frag_coord_to_uv, position_ndc_to_world, uv_to_ndc},
};

struct Look {
    hole: Hole,
    luminance: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> look: Look;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var evening: texture_cube<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var evening_sampler: sampler;

@vertex
fn vertex(compressed: Vertex) -> @builtin(position) vec4<f32> {
    let in = decompress_vertex(compressed, compressed.instance_index);
    // As far away as depth goes, so that only open sky is drawn over.
    return vec4(in.position.xy, 0.0, 1.0);
}

@fragment
fn fragment(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let behind = position_ndc_to_world(vec3(uv_to_ndc(frag_coord_to_uv(position.xy)), 1e-4));
    let ray = normalize(behind - view.world_position);
    let path = follow(ray, look.hole);
    let sky = textureSampleLevel(evening, evening_sampler, path.from_sky * vec3(1.0, 1.0, -1.0), 0.0).rgb;
    let light = path.light + path.through * dark_sky(path.from_sky, sky, look.hole, true) + shock(ray, look.hole);
    return vec4(light * look.luminance * view.exposure, 1.0);
}
