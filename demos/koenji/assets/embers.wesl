// debris.rs supplies four coincident vertices per particle. The UV picks the
// corner of the screen-facing square. The centre moves in world space, so
// depth testing can hide a mote behind a sign as the camera moves past.
// Daylight reuses the ember mesh for dust. Negative start.y reserves a drop.

import super::drips::impact;
import demo_kit::scene::is_clear;
import bevy_pbr::render::mesh_view_bindings::{view, globals};

// Mirrors `Embers` in demos/koenji/src/debris.rs.
struct Embers {
    since_tear: f32,
    rush: f32,
    night: f32,
    seconds: f32,
    summer: f32,
    to_sun: vec3<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> embers: Embers;

struct Corner {
    @builtin(vertex_index) index: u32,
    // x and z where it starts, and in y a number from 0 to 1 that says how high it will climb.
    @location(0) start: vec3<f32>,
    @location(2) uv: vec2<f32>,
}

struct Spark {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) brightness: f32,
    @location(2) slant: f32,
    @location(3) tint: vec3<f32>,
    @location(4) @interpolate(flat) dust: u32,
}

@vertex
fn vertex(corner: Corner) -> Spark {
    var out: Spark;
    let id = f32(corner.index / 4u);
    let start = corner.start;
    let phase = id * 2.413;
    out.uv = corner.uv;
    out.position = vec4(0.0, 0.0, -1.0, 1.0);
    out.dust = 0u;
    // In daylight the same quads carry drifting dust, pollen and droplets.
    if embers.summer > 0.0 {
        let t = globals.time;
        var at: vec3<f32>;
        var size: vec2<f32>;
        if start.y < 0.0 {
            // The old train covers the west track north of the stair.
            if start.x < 0.0 && start.z < 0.0 { return out; }
            let hit = impact(start.xz, t);
            // The 4.8 s timer wraps at impact. During its final 0.8 s the
            // remaining height is ½g(T² - t²). At t = T it reaches the water
            // at y = -0.5 and water.wesl starts a ring at that same XZ.
            let fall = hit.z - 4.0;
            if fall < 0.0 { return out; }
            at = vec3(hit.x, -0.5 + 4.905 * (0.64 - fall * fall), hit.y);
            size = vec2(0.013, 0.014 + 0.066 * fall);
            out.tint = vec3(0.59, 0.78, 0.96);
            let range = distance(at, view.world_position);
            out.brightness = 0.23 * smoothstep(0.0, 0.15, fall)
                * smoothstep(0.6, 1.3, range) * (1.0 - smoothstep(4.0, 11.0, range));
        } else {
            // Repeat the field every 32 m along the track. Select the closest
            // copy in world space. It wraps only beyond the distance fade.
            let dz = start.z - view.world_position.z;
            // Rounding changes the copy only at ±16 m. Even with its drift,
            // a mote is invisible there because the fade ends at 13 m.
            let z = start.z - 32.0 * round(dz / 32.0);
            let grain = fract(start.x * 13.73 + start.z * 9.41);
            let speed = 0.58 + grain * 0.64;
            let eddy = phase + t * speed * 0.49;
            at = vec3(start.x, 0.18 + start.y * 4.4, z) + vec3(
                0.58 * sin(eddy) + 0.11 * cos(t * 0.73 + z),
                0.24 * sin(phase - t * speed * 0.67) + 0.08 * cos(eddy),
                0.38 * cos(eddy * 0.83 + start.x));
            let range = distance(at, view.world_position);
            if range > 13.0 || range < 0.42 { return out; }
            let glint = 0.5 + 0.5 * sin(eddy * 2.7 + grain);
            let focus = smoothstep(0.42, 1.4, range);
            // A subpixel point disappears during temporal denoising. Give
            // distant specks a minimum projected width, then fade their light.
            let diameter = mix(0.012, 0.033, grain * grain);
            size = vec2(max(diameter, 0.0060 * range) * (1.5 - 0.5 * focus));
            out.dust = 1u;
            out.tint = mix(vec3(0.99, 0.94, 0.80), vec3(1.0, 0.81, 0.46), grain);
            out.brightness = focus * (1.0 - smoothstep(4.0, 13.0, range))
                * (0.10 + 0.26 * grain) * (0.42 + 0.58 * glint * glint);
        }
        out.brightness *= embers.summer;
        if out.brightness < 0.002 { return out; }
        let clip = view.clip_from_world * vec4(at, 1.0);
        if clip.w <= 0.0 || any(abs(clip.xy) > vec2(clip.w * 1.05)) { return out; }
        if out.dust != 0u {
            // Each vertex tests the same centre. Testing the four displaced
            // corners instead could leave half a bright mote at a roof edge.
            let lit = is_clear(at, embers.to_sun, 400.0);
            out.brightness *= select(0.11, 1.0, lit);
        }
        let offset = (corner.uv - 0.5) * size * view.clip_from_view[1][1] * vec2(view.viewport.w / view.viewport.z, 1.0);
        out.position = vec4(clip.xy + offset, clip.zw);
        out.slant = 1.0;
        return out;
    }
    if start.y < 0.0 || embers.since_tear < 0.0 || embers.night <= 0.0 { return out; }
    out.tint = vec3(1.0, 0.283, 0.038);
    // Out over the tracks there is more air to climb.
    let air = smoothstep(3.9, 4.6, abs(start.x));
    let age = embers.since_tear - fract(phase * 0.72) * 1.8;
    if age < 0.0 { return out; }
    let v = clamp(age * 0.32, 0.0, 1.0);
    let rush = embers.rush;
    let k = v * (2.0 - v) + rush;
    let swirl = embers.seconds;
    let at = vec3(start.x, start.y * (3.6 + air * 15.0) * k, start.z) + k * vec3(
        sin(phase + swirl) * 0.43 + rush * 2.1,
        cos(phase + swirl * 0.81) * 0.26,
        sin(phase + swirl * 0.65) * 0.53 - rush * 4.0,
    );
    let distance = length(at - view.world_position);
    let rhythm = 0.61 + 0.39 * sin(id * 0.98 + swirl * 1.22);
    let seen = (1.0 - smoothstep(6.0, 23.0, distance)) * smoothstep(0.21, 1.0, distance);
    out.brightness = embers.night * seen * smoothstep(0.02, 0.49, at.y) * rhythm * rhythm
        * (1.14 + start.y * 5.2);
    out.slant = 1.0 - rush * 0.79;
    // Pixels across, for a picture 1350 high.
    let across = clamp((start.y * 48.0 + 9.0) / max(distance, 0.2), 3.5, 30.0) * view.viewport.w / 1350.0;
    let clip = view.clip_from_world * vec4(at, 1.0);
    let offset = (corner.uv - 0.5) * across * 2.0 / view.viewport.zw * clip.w;
    out.position = vec4(clip.xy + offset, clip.zw);
    if out.brightness <= 0.0 { out.position = vec4(0.0, 0.0, -1.0, 1.0); }
    return out;
}

@fragment
fn fragment(spark: Spark) -> @location(0) vec4<f32> {
    let p = spark.uv - 0.5;
    let r = length(p);
    if spark.dust != 0u {
        let mote = exp(-41.0 * r * r) + 0.12 * exp(-14.0 * r * r);
        return vec4(spark.tint * spark.brightness * mote * 7.5, 0.0);
    }
    let core = 1.0 - smoothstep(0.011, 0.129, length(p * vec2(1.0, spark.slant)));
    let light = spark.tint * (exp(-8.0 * r) * 0.24 + core * 2.3);
    return vec4(light * spark.brightness * (1.0 - smoothstep(0.33, 0.5, r)) * 4.0, 0.0);
}
