// The black hole, followed light ray by light ray. Lengths here are in radii of its horizon.
//
// Light near a hole that does not spin bends as if pulled by a force of 1.5 h^2 / r^4, where h is the
// ray's angular momentum. Stepping along that path gives the shadow, the ring of light around it
// and the far side of the disc lifted over the top, with nothing drawn by hand.

// Mirrors `Hole` in demos/koenji/src/hole.rs.
struct Hole {
    /// Where it stands in the sky, and the axis its disc turns about.
    toward: vec3<f32>,
    size: f32,
    axis: vec3<f32>,
    seconds: f32,
    /// How much of the daylight is gone.
    night: f32,
    /// Seconds since it was called and since it was sent away, or -1.
    opened: f32,
    closed: f32,
    origin: f32,
    wave_age: f32,
    wave_strength: f32,
    ignition: f32,
    flare: f32,
}

/// Angle from the middle of the shadow to its edge, fully open.
const SHADOW: f32 = 0.13;
/// The last orbit that holds, where the disc ends.
const INNER: f32 = 3.0;
const OUTER: f32 = 14.0;
/// Beyond this, light goes straight.
const REACH: f32 = 40.0;

fn hash(p: vec3<f32>) -> f32 {
    var q = fract(p * 0.1031);
    q += dot(q, q.zyx + 31.32);
    return fract((q.x + q.y) * q.z);
}

fn noise(p: vec3<f32>) -> f32 {
    let cell = floor(p);
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    let low = mix(mix(hash(cell), hash(cell + vec3(1.0, 0.0, 0.0)), s.x),
        mix(hash(cell + vec3(0.0, 1.0, 0.0)), hash(cell + vec3(1.0, 1.0, 0.0)), s.x), s.y);
    let high = mix(mix(hash(cell + vec3(0.0, 0.0, 1.0)), hash(cell + vec3(1.0, 0.0, 1.0)), s.x),
        mix(hash(cell + vec3(0.0, 1.0, 1.0)), hash(cell + vec3(1.0, 1.0, 1.0)), s.x), s.y);
    return mix(low, high, s.z);
}

/// Noise summed over `count` scales, from 0 to about 1.
fn layers(p: vec3<f32>, count: i32) -> f32 {
    var sum = 0.0;
    var share = 0.5;
    var at = p;
    for (var i = 0; i < count; i++) {
        sum += noise(at) * share;
        share *= 0.5;
        at = at * 2.03 + vec3(4.7, 3.2, 1.9);
    }
    return sum / (1.0 - share * 2.0 + 0.0001);
}

/// Gas drawn out into threads along its orbit, as it lies after turning for `seconds`.
fn threads(r: f32, angle: f32, seconds: f32, seed: f32) -> f32 {
    // The inside laps the outside, which winds the threads into spirals.
    let around = angle - 5.0 * pow(r, -1.5) * seconds;
    let p = vec3(cos(around) * 2.2, sin(around) * 2.2, log(r) * 13.0 + seed);
    var sum = 0.0;
    var share = 0.5;
    var scale = 1.0;
    for (var i = 0; i < 5; i++) {
        sum += noise(p * vec3(scale, scale, scale * 1.25)) * share;
        share *= 0.55;
        scale *= 2.1;
    }
    return sum / 1.05;
}

/// Light from the disc where a ray crosses it, and how much of what is behind it hides.
fn disc(at: vec3<f32>, ray: vec3<f32>, hole: Hole) -> vec4<f32> {
    let r = length(at);
    if r < INNER * 0.92 || r > OUTER { return vec4(0.0); }
    let east = normalize(cross(hole.axis, hole.toward));
    let angle = atan2(dot(at, cross(hole.axis, east)), dot(at, east));

    // Left to wind for ever the threads would grow too fine to see, so two windings take turns.
    const WINDING: f32 = 16.0;
    let turn = fract(hole.seconds / WINDING);
    let other = fract(turn + 0.5);
    let gas = mix(threads(r, angle, other * WINDING, 40.0), threads(r, angle, turn * WINDING, 0.0),
        1.0 - abs(turn * 2.0 - 1.0));
    let edges = smoothstep(INNER * 0.92, INNER * 1.12, r) * (1.0 - smoothstep(OUTER * 0.55, OUTER, r));
    let density = edges * smoothstep(0.22, 0.75, gas);

    // Gas coming toward the eye is brighter and bluer, and light climbing out loses some of both.
    let orbit = normalize(cross(hole.axis, at)) * sqrt(0.5 / (r - 1.0));
    let shift = sqrt(1.0 - 1.5 / r) / (1.0 + dot(orbit, normalize(ray)));
    let heat = 7200.0 * pow(INNER / r, 0.75) * shift;
    let colour = pow(vec3(1.0, 0.50, 0.17), vec3(clamp(4800.0 / heat, 0.35, 3.0)));
    // The full effect would leave one side nearly black, so it is eased.
    let glow = 1.3 * pow(INNER / r, 1.3) * pow(shift, 2.2);
    return vec4(colour * glow * density * (0.35 + gas * gas * 2.6), density * 0.92);
}

/// The sky once the sun is gone: the same clouds turned cold, lit orange where the disc reaches them,
/// with the stars behind. `ray` is where the light came from, after the hole bent it.
fn dark_sky(ray: vec3<f32>, evening: vec3<f32>, hole: Hole, has_stars: bool) -> vec3<f32> {
    // The photograph is clear sky with the sun in it, so the night brings clouds of its own, drifting.
    let ahead = dot(ray, hole.toward);
    let drift = vec3(hole.seconds * 0.004, 0.0, hole.seconds * 0.002);
    let haze = layers(ray * vec3(2.6, 6.0, 2.6) + drift, 4);
    let wisps = layers(ray * vec3(8.0, 19.0, 8.0) + drift * 2.0 + haze * 1.6, 3);
    let thick = smoothstep(0.36, 0.74, haze * 0.62 + wisps * 0.38) * smoothstep(-0.05, 0.12, ray.y);
    let low = smoothstep(-0.14, 0.56, ray.y);
    var dark = mix(vec3(0.010, 0.030, 0.042), vec3(0.0006, 0.0017, 0.0065), low) * (0.45 + thick * 0.9);
    dark += vec3(0.004, 0.026, 0.040) * smoothstep(0.55, 0.95, thick) * (1.0 - low * 0.6);
    if has_stars {
        let p = ray * 170.0;
        let cell = floor(p);
        let pick = hash(cell);
        let off = fract(p) - 0.5 - 0.5 * (vec3(hash(cell + 7.1), hash(cell + 13.7), hash(cell + 29.3)) - 0.5);
        let star = step(0.965, pick) * pow(hash(cell + 3.3), 6.0) * exp(-dot(off, off) * 42.0);
        let tone = mix(vec3(1.0, 0.75, 0.55), vec3(0.6, 0.78, 1.0), hash(cell + 51.0));
        dark += tone * star * 1.4 * smoothstep(0.02, 0.3, ray.y) * (1.0 - thick * 0.8);
    }
    dark *= 0.5 + 0.5 * hole.size;

    // The disc lights the clouds around it, most of all along the plane it lies in.
    if ahead > 0.0 && hole.size > 0.004 {
        let east = normalize(cross(hole.axis, hole.toward));
        let up = cross(hole.toward, east);
        let radius = SHADOW * hole.size;
        let p = vec2(dot(ray, east), dot(ray, up)) / radius;
        let d = length(p);
        let fire = vec3(1.0, 0.29, 0.058);
        let lit = 0.35 + thick * 1.2;
        var glow = fire * lit * (exp(-1.9 * abs(d - 1.0)) * 0.35 + exp(-0.6 * d) * 0.1);
        glow += vec3(1.0, 0.45, 0.14) * 0.13 * exp(-4.6 * abs(p.y) / (1.0 + 0.2 * abs(p.x))) * exp(-0.21 * abs(p.x));
        dark += glow * 0.06 * hole.size * smoothstep(0.0, 0.6, ahead);
    }
    return mix(evening, dark, hole.night);
}

/// Broken filaments light along the future disc plane before there is a shadow.
/// Evaluate them in direction space so they also appear in glass and train windows.
fn ignite(ray: vec3<f32>, hole: Hole) -> vec3<f32> {
    let energy = hole.ignition;
    if energy <= 0.0 || dot(ray, hole.toward) < 0.90 { return vec3(0.0); }
    let east = normalize(cross(hole.axis, hole.toward));
    let p = vec2(dot(ray, east), dot(ray, cross(hole.toward, east)));
    let t = hole.seconds;
    let extent = 0.018 + 0.31 * energy;
    let along = abs(p.x) / extent;
    let envelope = 1.0 - smoothstep(0.18, 1.0, along);
    let q = vec3(p.x * 36.0, t * 8.0, 7.3);
    let bend = layers(q, 4) - 0.5;
    let seam = abs(p.y + bend * (0.009 + abs(p.x) * 0.34));
    let heat = smoothstep(0.26, 0.8, noise(q * 0.57)) * envelope;
    let thread = exp(-seam * 780.0) + 0.11 * exp(-seam * 90.0);
    let r = length(p);
    let ring = abs(r - SHADOW * (0.18 + 0.82 * energy) - 0.018 * bend);
    let arc = smoothstep(0.46, 0.72, noise(vec3(p * 31.0, t * 5.0))) * exp(-ring * 430.0);
    let core = exp(-r * 75.0) * (0.45 + 1.6 * noise(q));
    return energy * (vec3(1.0, 0.34, 0.065) * (heat * thread * 3.0 + arc)
        + vec3(1.0, 0.81, 0.52) * core);
}

/// A faint pressure front, then hot shells at the tear and the snap.
fn shock(ray: vec3<f32>, hole: Hole) -> vec3<f32> {
    var light = ignite(ray, hole);
    let age = hole.wave_age;
    if age < 0.0 || age > 1.45 { return light; }
    let angle = acos(clamp(dot(ray, hole.toward), -1.0, 1.0));
    let faint = hole.wave_strength < 0.5;
    let distance = abs(angle - age * select(1.65, 1.12, faint));
    let ring = exp(-85.0 * distance) + 0.19 * exp(-14.0 * distance);
    let tint = select(vec3(1.0, 0.32, 0.065), vec3(0.39, 0.64, 0.82), faint);
    light += tint * ring * exp(-2.6 * age) * hole.wave_strength * 0.58;
    return light;
}

struct Path {
    /// Where the light came from before the hole bent it.
    from_sky: vec3<f32>,
    /// What the disc added, and how much of the sky is left.
    light: vec3<f32>,
    through: f32,
}

fn follow(ray: vec3<f32>, hole: Hole) -> Path {
    var path = Path(ray, vec3(0.0), 1.0);
    if hole.size < 0.004 { return path; }
    // A shadow looks 2.6 times as wide as the horizon, so this far off it has the angle asked for.
    let distance = 2.598 / (SHADOW * hole.size);
    var at = -hole.toward * distance;
    var way = ray;
    let nearest = -dot(at, ray);
    let miss = length(at + ray * nearest);
    if miss > REACH { return path; }
    if distance > REACH {
        if nearest < 0.0 { return path; }
        at += ray * (nearest - sqrt(REACH * REACH - miss * miss));
    }
    let momentum = cross(at, way);
    let pull = -1.5 * dot(momentum, momentum);
    var side = dot(at, hole.axis);
    for (var i = 0; i < 160; i++) {
        let r = length(at);
        if r < 1.02 { path.through = 0.0; break; }
        if r > REACH * 1.001 && dot(at, way) > 0.0 { break; }
        let stride = r * select(0.10, 0.05, r < 5.0);
        // Half a push, a step, half a push: errors cancel instead of piling up.
        way += at * (pull / pow(r, 5.0) * stride * 0.5);
        let next = at + way * stride;
        let beyond = length(next);
        way += next * (pull / pow(beyond, 5.0) * stride * 0.5);
        let next_side = dot(next, hole.axis);
        if side * next_side < 0.0 {
            let crossing = mix(at, next, side / (side - next_side));
            let gas = disc(crossing, way, hole);
            path.light += path.through * gas.rgb * (1.0 + 2.4 * hole.flare);
            path.through *= 1.0 - gas.a;
        }
        side = next_side;
        at = next;
    }
    path.from_sky = normalize(way);
    return path;
}
