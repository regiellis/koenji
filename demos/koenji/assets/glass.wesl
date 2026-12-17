// Flat glass: what is behind it, less what the glass and its dirt keep, plus a traced reflection.
// Output is premultiplied: light added in rgb, light removed in alpha.

import demo_kit::scene::{first_hit, is_clear};
import bevy_pbr::render::{forward_io::VertexOutput, mesh_view_bindings::view};

// Mirrors `Glass` in demos/koenji/src/glass.rs.
struct Glass {
    tint: vec4<f32>,
    to_sun: vec3<f32>,
    luminance: f32,
    sunlight: vec3<f32>,
    mirror: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> glass: Glass;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var sky_map: texture_cube<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var sky_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var marks: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var marks_sampler: sampler;

const PI: f32 = 3.14159265;

fn sky(ray: vec3<f32>, level: f32) -> vec3<f32> {
    return textureSampleLevel(sky_map, sky_sampler, ray * vec3(1.0, 1.0, -1.0), level).rgb;
}

/// Light a matt surface sends on, in units of `luminance`. Under the roof little of the sky is in
/// view, and what is there reflects about as much again.
fn lit(at: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    let facing = dot(normal, glass.to_sun);
    var light = sky(normalize(normal + vec3(0.0, 0.2, 0.0)), 8.0) * 0.35;
    if facing > 0.0 && is_clear(at + normal * 0.01, glass.to_sun, 400.0) {
        light += glass.sunlight * facing / PI;
    }
    return light;
}

// A few overlapping oily pads, 12–18 mm wide. Put them near the selection
// buttons and at hand height on the platform side of the gates. The train
// passes outside this strip, so the marks cannot slide over its windows.
fn touches(p: vec3<f32>, footprint: f32) -> f32 {
    let x = abs(p.x);
    let gate = abs(x - 3.9) < 0.16 && p.y > 0.68 && p.y < 0.98;
    let vendor = abs(x - 0.713) < 0.005 && p.y > 0.90 && p.y < 1.64;
    if !(gate || vendor) || footprint > 0.012 { return 0.0; }
    let grid = p.zy * vec2(8.0, 9.0);
    let cell = floor(grid);
    let seed = fract(sin(dot(cell, vec2(7.37, 43.19)) + sign(p.x) * 0.83) * 137.1);
    let reach = select(0.36, 0.76, vendor);
    if seed > reach { return 0.0; }
    let offset = vec2(seed, fract(seed * 16.3)) * 0.4 + 0.3;
    let q = (fract(grid) - offset) / vec2(8.0, 9.0);
    let u = vec2(q.x + (seed - 0.3) * q.y, q.y * 0.72);
    let d = min(length(u), length(u - vec2(0.015, 0.003)));
    let ridges = 1.0 + 0.28 * cos(12100.0 * d) * (1.0 - smoothstep(0.00008, 0.00031, footprint));
    return ridges * (1.0 - smoothstep(0.003, 0.009, d))
        * (1.0 - smoothstep(0.003, 0.012, footprint));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let dirt = textureSample(marks, marks_sampler, in.uv) * glass.tint;
    let ray = normalize(in.world_position.xyz - view.world_position);
    var normal = normalize(in.world_normal);
    if dot(normal, ray) > 0.0 { normal = -normal; }

    // Schlick's approximation gives the reflectance of one face. The ray
    // points into the pane, so -ray points back towards the eye.
    // With equal faces and no absorption, the reflected paths add up to
    // F + (1-F)^2 * F * (1 + F^2 + F^4 + ...) = 2F / (1+F).
    // At F = 0.04 the pane reflects 7.69%. At grazing angles it tends to 100%.
    let face = glass.mirror + (1.0 - glass.mirror) * pow(1.0 - saturate(dot(normal, -ray)), 5.0);
    let share = 2.0 * face / (1.0 + face);
    let touch = touches(in.world_position.xyz, length(fwidth(in.world_position.xyz))) * 0.067;
    let mirrored = reflect(ray, normal);
    let hit = first_hit(in.world_position.xyz + normal * 0.01, mirrored, 300.0, 0.001);
    var light = sky(mirrored, 0.0) * glass.luminance;
    if hit.distance >= 0.0 {
        let at = in.world_position.xyz + normal * 0.01 + mirrored * hit.distance;
        light = hit.base_color * lit(at, hit.normal) * glass.luminance + hit.emissive;
    }
    // Dark or clean glass is spared the ray.
    var film = dirt.rgb * dirt.a;
    if max(film.r, max(film.g, film.b)) > 0.03 {
        film *= lit(in.world_position.xyz, normal) * glass.luminance;
    } else {
        film = vec3(0.0);
    }
    if touch > 0.0 {
        let scatter = sky(normal, 7.0) * (glass.luminance * 0.24);
        film = mix(film, scatter, touch);
    }
    let kept = mix(dirt.a, 1.0, touch) * (1.0 - share) + share;
    return vec4((light * share + film * (1.0 - share)) * view.exposure, kept);
}
