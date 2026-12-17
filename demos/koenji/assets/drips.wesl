// A drop and the ripple it starts must agree on both the place and the time.
fn hash(cell: vec2<f32>) -> f32 {
    return fract(fract(dot(cell, vec2(0.06711056, 0.00583715))) * 52.9829189);
}

// The two shaders never send events to one another. A cell always gives
// the same seed, so both can reconstruct the position and clock independently.
// XY holds world XZ. The third component is seconds since the last impact.
fn impact(cell: vec2<f32>, time: f32) -> vec3<f32> {
    let seed = hash(cell);
    let origin = (cell + 0.3 + vec2(seed, hash(cell + 16.0)) * 0.4) / 0.48;
    return vec3(origin, (time + seed * 24.0) % 4.8);
}
