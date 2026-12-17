// A `StandardMaterial` with the grime and wear of soil.wesl over it, as `Grimy` draws it.

import bevy_pbr::render::{
    pbr_functions::alpha_discard,
    pbr_fragment::pbr_input_from_standard_material,
};
import demo_kit::soil::{soil, column, noise};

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

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    pbr_input.material.base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color,
    );

    let soiled = soil(
        in.world_position.xyz,
        normalize(in.world_normal),
        pbr_input.material.base_color.rgb,
        pbr_input.material.perceptual_roughness,
    );
    pbr_input.material.base_color = vec4(soiled.color, pbr_input.material.base_color.a);
    pbr_input.material.perceptual_roughness = soiled.roughness;

    // Hands polish exposed steel at waist height. The direction of the fine
    // scratches follows the long horizontal edges of rails and counter tops.
    let p = in.world_position.xyz;
    let n = abs(in.world_normal);
    let above = p.y - column(p.xz).b;
    let reach = smoothstep(0.42, 0.75, above) * (1.0 - smoothstep(1.26, 1.42, above));
    let contact = reach * smoothstep(0.49, 0.70, pbr_input.material.metallic);
    let along = select(p.x, p.z, n.x > n.z || n.y > 0.7);
    let across = select(p.y, p.x, n.y > 0.7);
    let lines = noise(vec2(along * 0.46, across * 37.0)).r;
    let polish = smoothstep(0.28, 0.68, noise(vec2(along * 0.58, across * 1.7)).r);
    let worn = mix(soiled.roughness, 0.19, polish * 0.65) + (lines - 0.5) * 0.42;
    pbr_input.material.perceptual_roughness = mix(soiled.roughness, clamp(worn, 0.13, 0.92), contact);

@if(PREPASS_PIPELINE)
    let out = deferred_output(in, pbr_input);
@if(!PREPASS_PIPELINE)
    var out: FragmentOutput;
@if(!PREPASS_PIPELINE)
    out.color = main_pass_post_lighting_processing(pbr_input, apply_pbr_lighting(pbr_input));
    return out;
}
