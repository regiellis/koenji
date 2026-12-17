// Grime and wear, laid by where a point is rather than by its UVs, as a layer any material can put
// over its surface: import `demo_kit::soil::soil` and carry the bindings of `Grime` in grime.rs.
// grime.wesl is the plain case. The survey says, for each cell of ground, how high the top of
// everything over it stands, the lowest of that close by, and where the ground is.
//
// - Soil and shoe scuffs where a thing stands on the ground.
// - Rain streaks down walls open to the sky, darkest under their top edge; rain blows in a little
//   way under a roof's edge.
// - Paint chalked by the weather, wherever the sky reaches.
// - Dust on what faces up under cover, and trodden soil on what is walked on.
// - Iron dust from the brakes, low beside each track.

// Mirrors `Soil` in grime.rs.
struct Soil {
    corner: vec2<f32>,
    size: vec2<f32>,
    tracks: array<vec4<f32>, 4>,
    rails: vec4<f32>,
    strength: f32,
    ground: f32,
    track_count: u32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(120) var lid: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(121) var lid_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(122) var<uniform> survey: Soil;
@group(constants::MATERIAL_BIND_GROUP) @binding(123) var grain: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(124) var grain_sampler: sampler;

const SOIL: vec3<f32> = vec3(0.13, 0.115, 0.095);
const RUBBER: vec3<f32> = vec3(0.035, 0.034, 0.033);
const SOOT: vec3<f32> = vec3(0.05, 0.047, 0.043);
const DUST: vec3<f32> = vec3(0.34, 0.32, 0.29);
const BRAKES: vec3<f32> = vec3(0.17, 0.085, 0.045);

/// The survey over a point of the ground: lid, lowest lid near it, ground. Beyond it, open sky over
/// the site's ground.
fn column(xz: vec2<f32>) -> vec3<f32> {
    let uv = (xz - survey.corner) / survey.size;
    let found = textureSampleLevel(lid, lid_sampler, uv, 0.0).rgb;
    let beyond = any(uv < vec2(0.0)) || any(uv > vec2(1.0));
    return select(found, vec3(-1000.0, -1000.0, survey.ground), beyond);
}

/// How much brake dust reaches a point: most within a metre or so of a track and low over its rails.
fn brake_dust(p: vec3<f32>) -> f32 {
    var most = 0.0;
    for (var i = 0u; i < min(survey.track_count, 4u); i++) {
        let track = survey.tracks[i];
        let along = track.zw - track.xy;
        let t = clamp(dot(p.xz - track.xy, along) / max(dot(along, along), 1e-6), 0.0, 1.0);
        let off = distance(p.xz, track.xy + along * t);
        let beside = 1.0 - smoothstep(1.2, 3.4, off);
        let low = 1.0 - smoothstep(survey.rails[i] + 0.2, survey.rails[i] + 2.2, p.y);
        most = max(most, beside * low);
    }
    return most;
}

fn noise(q: vec2<f32>) -> vec4<f32> {
    return textureSample(grain, grain_sampler, q);
}

struct Soiled {
    color: vec3<f32>,
    roughness: f32,
}

fn soil(position: vec3<f32>, normal: vec3<f32>, color: vec3<f32>, roughness: f32) -> Soiled {
    let p = position;
    let n = normal;
    let wall = 1.0 - smoothstep(0.55, 0.85, abs(n.y));
    let top = smoothstep(0.7, 0.95, n.y);
    // Along a wall, for marks that run across it or down it.
    let along = select(p.x, p.z, abs(n.x) > abs(n.z));
    let q = select(vec2(along, p.y), p.xz, abs(n.y) > 0.7);
    let blotch = noise(q * 0.31).r;
    let detail = noise(q * 1.9).r;
    let streaks = noise(vec2(along * 2.7, p.y * 0.11)).r;
    let rubs = noise(vec2(along * 0.45, p.y * 7.0)).r;

    let here = column(p.xz);
    let outside = column(p.xz + n.xz * 0.2);
    let inside = column(p.xz - n.xz * 0.12);

    // The ground a wall stands on is the ground in front of it.
    let above = p.y - outside.b;
    let band = 0.1 + 0.28 * blotch + 0.08 * detail;
    let kick = (1.0 - smoothstep(0.0, band, above)) * wall;
    let scuffs = smoothstep(0.66, 0.84, rubs) * (1.0 - smoothstep(0.08, 0.4, above)) * wall;

    // Open to the sky where nothing near is higher than the point.
    let open = 1.0 - smoothstep(p.y - 0.15, p.y + 0.35, outside.g);
    let under_top = max(inside.r - p.y, 0.0);
    let reach = 0.5 + 2.6 * blotch;
    let runs = open * wall * (smoothstep(0.42, 0.72, streaks) * (1.0 - smoothstep(0.0, reach, under_top)) * 0.85 + 0.12 * detail);

    let covered = smoothstep(0.12, 0.5, here.r - p.y);
    // What lies at the level of the floor is walked on: trodden in, not dusty.
    let raised = smoothstep(0.04, 0.15, p.y - here.b);
    let dust = top * covered * raised * (0.35 + 0.65 * smoothstep(0.3, 0.75, blotch));
    let trodden = top * (1.0 - raised) * (0.4 + 0.6 * blotch);
    let weathered = top * (1.0 - covered) * blotch;
    let sky = max(open * wall, top * (1.0 - covered));

    let brakes = brake_dust(p) * (0.45 + 0.55 * blotch);

    var c = color;
    let grey = vec3(dot(c, vec3(0.2126, 0.7152, 0.0722)));
    c = mix(c, grey * 1.1 + 0.015, 0.22 * sky);
    c *= 1.0 - 0.3 * weathered;
    c = mix(c, SOOT, runs * 0.6);
    c = mix(c, DUST, dust * 0.5);
    c = mix(c, BRAKES, brakes * 0.5);
    c = mix(c, SOIL, kick * 0.62 + trodden * 0.3);
    c = mix(c, RUBBER, scuffs * 0.6);

    var rough = roughness;
    rough = mix(rough, 0.95, max(max(dust, kick), brakes) * 0.8);
    rough = mix(rough, min(rough + 0.15, 1.0), max(runs, 0.6 * sky));

    let s = survey.strength;
    return Soiled(mix(color, c, s), mix(roughness, rough, s));
}
