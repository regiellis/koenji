// The water of 2126. The track bed is flooded half a metre deep: what lies on it is seen bent and
// dimmed through green water, under the light the waves gather. The puddles on the platform are a
// film, too shallow to colour anything, that mirrors what is over it. Both mirror the scene by
// tracing it.
//
// Colours are radiance times the camera's exposure, the unit of the image behind the surface.

import super::drips::impact;
import demo_kit::scene::{first_hit, is_clear};
import bevy_pbr::{
    prepass::utils::prepass_depth,
    render::{
        forward_io::VertexOutput,
        mesh_view_bindings::{globals, view, view_transmission_texture, view_transmission_sampler},
        view_transformations::{frag_coord_to_uv, position_ndc_to_world, uv_to_ndc},
    },
};

const PI: f32 = 3.14159265359;

// Mirrors `Water` in demos/koenji/src/water.rs.
struct Water {
    to_sun: vec3<f32>,
    luminance: f32,
    sunlight: vec3<f32>,
    flooded: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> water: Water;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var sky_map: texture_cube<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var sky_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var waves: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var waves_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(5) var bank: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(6) var bank_sampler: sampler;

fn sky(ray: vec3<f32>, level: f32) -> vec3<f32> {
    return textureSampleLevel(sky_map, sky_sampler, ray * vec3(1.0, 1.0, -1.0), level).rgb;
}

fn wave(at: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(waves, waves_sampler, at, 0.0);
}

fn scene_color(uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(view_transmission_texture, view_transmission_sampler, uv, 0.0).rgb;
}

fn scene_position(uv: vec2<f32>) -> vec3<f32> {
    let frag_coord = uv * view.viewport.zw + view.viewport.xy;
    let depth = max(prepass_depth(vec4(frag_coord, 0.0, 0.0), 0u), 1e-6);
    return position_ndc_to_world(vec3(uv_to_ndc(uv), depth));
}

/// How far a point of the platform is inside a puddle, in metres.
fn margin(at: vec2<f32>) -> f32 {
    if abs(at.x) > 4.25 || abs(at.y) > 54.0 { return -0.62; }
    let uv = at / vec2(8.5, 108.0) + 0.5;
    return (textureSampleLevel(bank, bank_sampler, uv, 0.0).r - 0.5) * 1.244;
}

/// The slope of one ring spreading from where a drop fell.
fn ring(d: vec2<f32>, age: f32, speed: f32) -> vec2<f32> {
    let r = length(d);
    let u = r - age * speed;
    let band = exp(-11.0 * abs(u)) + 0.44 * exp(-6.0 * abs(u + 0.19));
    let f = cos(u * 59.0) * band * smoothstep(0.0, 0.09, age) * (1.0 - smoothstep(0.17, 1.68, age));
    return d * f / max(r, 0.014);
}

/// The slope of the surface: wind on the open water, less on a sheltered puddle, and drops falling
/// from the leaves.
fn slope(at: vec2<f32>, time: f32) -> vec2<f32> {
    let wind = mix(0.33, 1.0, water.flooded);
    let drift = vec2(0.028, -0.052) * time;
    let a = wave(at * vec2(0.33, 0.51) + drift).rg - 0.5;
    let b = wave(at.yx * vec2(0.61, 0.38) - drift * 0.77).gr - 0.5;
    let c = wave(at * vec2(1.64, 2.1) + drift * 1.62).rg - 0.5;
    var s = (a * 0.047 + b * 0.031 + c * 0.015) * wind;
    let hit = impact(floor(at * 0.48), time);
    s += ring(at - hit.xy, hit.z, 0.47) * 0.023;
    return s;
}

/// Light the waves gather on the bed below them.
fn caustic(at: vec2<f32>, time: f32) -> f32 {
    let drift = vec2(0.019, -0.031) * time;
    let uv = at * 0.446;
    let a = wave(uv + drift).b;
    let b = wave(uv.yx * 1.38 - drift * 0.81).b;
    return a * b * 1.8 + (a + b) * 0.54;
}

/// Light a matt surface out of the camera's sight sends on, in units of `luminance`: the sun if it
/// reaches, and the sky, of which the ruins hide about half.
fn lit(at: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    var light = sky(normalize(normal + vec3(0.0, 0.2, 0.0)), 8.0) * 0.5;
    let facing = dot(normal, water.to_sun);
    if facing > 0.0 && is_clear(at + normal * 0.01, water.to_sun, 400.0) {
        light += water.sunlight * facing / PI;
    }
    return light;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let world = in.world_position.xyz;
    let to_surface = world - view.world_position;
    let range = length(to_surface);
    let ray = to_surface / range;
    let uv = frag_coord_to_uv(in.position.xy);
    let exposure = view.exposure * water.luminance;
    let time = globals.time;
    let flooded = water.flooded > 0.5;

    // On the platform, only the hollows hold water, and its edge creeps up the dry paving.
    var wet = 1.0;
    if !flooded {
        wet = smoothstep(-0.018, 0.026, margin(world.xz));
        if wet <= 0.0 { discard; }
    }
    let straight = scene_position(uv);
    // Something stands in the puddle, or the paving rises through it.
    if !flooded && straight.y > world.y - 0.002 { discard; }

    // Ripples far off are too fine to see, and only roughen the mirror.
    let s = slope(world.xz, time) * (1.0 - 0.83 * smoothstep(6.0, 25.0, range));
    let normal = normalize(vec3(s.x, 1.0, s.y));
    let facing = saturate(dot(normal, -ray));
    let fresnel = 0.02 + 0.98 * pow(1.0 - facing, 5.0);

    let mirrored = reflect(ray, normal);
    let hit = first_hit(world + normal * 0.01, mirrored, 300.0, 0.002);
    var reflection = sky(mirrored, 0.0);
    if hit.distance >= 0.0 {
        let at = world + normal * 0.01 + mirrored * hit.distance;
        reflection = hit.base_color * lit(at, hit.normal) + hit.emissive / water.luminance;
    }
    reflection *= exposure;

    let sunlit = select(0.0, 1.0, is_clear(world + vec3(0.0, 0.02, 0.0), water.to_sun, 400.0));
    var color: vec3<f32>;
    if flooded {
        // The view bends with the surface. A bent sample that lands above the water has nothing to
        // show, so it falls back to looking straight through.
        let right = normalize(vec2(-ray.z, ray.x));
        let ahead = normalize(ray.xz);
        let column = world.y - straight.y;
        var bent_uv = uv + vec2(dot(s, right), -dot(s, ahead)) * 0.5 * saturate(column * 2.0) / max(range * 0.3, 1.0);
        var bed = scene_position(bent_uv);
        if bed.y > world.y - 0.01 || any(bent_uv != clamp(bent_uv, vec2(0.002), vec2(0.998))) {
            bent_uv = uv;
            bed = straight;
        }
        let depth = clamp(world.y - bed.y, 0.0, 2.0);
        // Down to the bed and back toward the eye, which refraction keeps within 49 degrees of
        // straight up.
        let down = max(-ray.y, 0.0);
        let path = depth + depth / sqrt(1.0 - (1.0 - down * down) / 1.777);
        // Per metre: red goes first, then green, then blue.
        let through = exp(-vec3(0.66, 0.28, 0.19) * path);
        // The gathered light lands where the sun's rays, bent at the surface, meet the bed.
        let gathered = caustic(bed.xz + water.to_sun.xz * depth * 0.72, time);
        let bed_sunlit = select(0.0, 1.0, is_clear(bed + vec3(0.0, 0.045, 0.0), water.to_sun, 400.0));
        let shimmer = min(2.6, gathered * 1.43) * bed_sunlit * smoothstep(0.0, 0.34, depth);
        let floor_light = 0.93 + shimmer;
        let daylight = water.sunlight * water.to_sun.y * sunlit + sky(vec3(0.0, 1.0, 0.0), 8.0) * PI * 0.5;
        // What the water itself sends back: a little green out of the light that enters it.
        let scattered = vec3(0.004, 0.05, 0.055) * daylight / PI * (1.0 - through) * exposure * (0.74 + 0.49 * shimmer);
        let below = scene_color(bent_uv) * floor_light * through + scattered;
        color = mix(below, reflection, min(0.94, 0.047 + 0.86 * fresnel));
    } else {
        // A film over the paving darkens it, and mirrors more than water a hand deep would.
        let paving = scene_color(uv);
        let film = mix(paving * vec3(0.53, 0.59, 0.61), reflection, min(0.96, 0.25 + 0.95 * fresnel));
        color = mix(paving, film, wet);
    }

    // The sun's own glint, sharp where the water is still.
    let glint = max(dot(mirrored, water.to_sun), 0.0);
    color += water.sunlight * vec3(1.0, 0.99, 0.91) * sunlit * wet * exposure
        * (pow(glint, 1860.0) * 17.0 + pow(glint, 140.0) * 0.67) / 9.6;
    return vec4(color, 1.0);
}
