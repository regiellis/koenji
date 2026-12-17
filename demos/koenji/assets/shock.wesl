// What the eye goes through as the hole tears open and as it collapses: a wave of bent light that
// runs out across the picture from it, a flash, and colours split at the edge of the lens.

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

// Mirrors `Shock` in demos/koenji/src/shock.rs.
struct Shock {
    /// Where the hole is in the picture, from 0 to 1 across and down.
    source: vec2<f32>,
    /// Width over height.
    aspect: f32,
    /// Seconds since the wave went out, or less than zero.
    since: f32,
    /// How open the hole is, which pulls the picture in a little.
    tide: f32,
    strength: f32,
}

@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var picture_sampler: sampler;
@group(0) @binding(2) var<uniform> shock: Shock;

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let lens = in.uv * 2.0 - 1.0;
    var uv = in.uv;
    var split = lens * dot(lens, lens) * 0.0006;
    var flash = 0.0;
    let age = shock.since;
    if age >= 0.0 && age < 0.82 {
        let radial = in.uv - shock.source;
        let r = length(radial * vec2(shock.aspect, 1.0));
        let faint = shock.strength < 0.5;
        let wave = (r - age * select(1.55, 1.03, faint)) * 19.0;
        // Concentrate the flash around the rupture, keeping the foreground legible.
        flash = select(shock.strength * exp(-9.0 * age) * (0.25 + 1.75 * exp(-4.0 * r)), 0.0, faint);
        let shell = shock.strength * exp(-abs(wave)) * smoothstep(-0.04, 0.06, age) * (1.0 - smoothstep(0.27, 0.82, age));
        uv += radial * shell * 0.055 + lens * flash * 0.011;
        split += radial * shell * 0.008 + lens * flash * 0.003;
    }
    uv -= lens * shock.tide * 0.008;
    let middle = textureSampleLevel(picture, picture_sampler, uv, 0.0);
    let colour = vec3(
        textureSampleLevel(picture, picture_sampler, uv + split, 0.0).r,
        middle.g,
        textureSampleLevel(picture, picture_sampler, uv - split, 0.0).b,
    );
    return vec4(colour + vec3(0.19, 0.154, 0.102) * flash * 0.83, middle.a);
}
