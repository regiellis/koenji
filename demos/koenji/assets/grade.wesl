// A film's grade over the finished picture, after the tone curve: blacks lifted toward a tint,
// highlights warmed, a soft S of contrast, colour drained from the deepest shadows and the brightest
// lights as film drains it, and the blues deepened where a year asks. The picture here is linear
// light from 0 to 1, so the grade is worked in a display gamma and taken back.

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

// Mirrors `Grade` in demos/koenji/src/grade.rs.
struct Grade {
    lift: vec3<f32>,
    contrast: vec3<f32>,
    gain: vec3<f32>,
    amount: f32,
    shadow_colour: f32,
    highlight_colour: f32,
    blue: f32,
    shade: vec3<f32>,
}

@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var picture_sampler: sampler;
@group(0) @binding(2) var<uniform> grade: Grade;

const GAMMA: f32 = 2.2;
const LUMA: vec3<f32> = vec3(0.2126, 0.7152, 0.0722);

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let original = textureSampleLevel(picture, picture_sampler, in.uv, 0.0);
    var g = pow(clamp(original.rgb, vec3(0.0), vec3(1.0)), vec3(1.0 / GAMMA));
    g = g + grade.lift * (1.0 - g);
    g = g * grade.gain;
    let s = clamp(g, vec3(0.0), vec3(1.0));
    g = mix(g, s * s * (3.0 - 2.0 * s), grade.contrast);
    let l = dot(g, LUMA);
    // Cool the open shade, preserving black and direct sun.
    let shade = smoothstep(0.035, 0.23, l) * (1.0 - smoothstep(0.27, 0.62, l));
    g += shade * grade.shade;
    let colour = mix(grade.shadow_colour, 1.0, smoothstep(0.0, 0.3, l))
        * mix(1.0, grade.highlight_colour, smoothstep(0.75, 1.0, l))
        // How blue and bright a colour is: none in greens, warm colours or cool shade, all in the sky.
        * mix(1.0, grade.blue, smoothstep(0.0, 0.035, g.b - max(g.r, g.g)) * smoothstep(0.35, 0.6, l));
    g = vec3(l) + (g - vec3(l)) * colour;
    let graded = pow(max(g, vec3(0.0)), vec3(GAMMA));
    return vec4(mix(original.rgb, graded, grade.amount), original.a);
}
