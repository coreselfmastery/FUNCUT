struct Params { amount: f32 }

// The grain's field: value noise - one hashed value every four pixels
// across and down, smoothly mixed between the corners, never a fresh
// random number at every pixel. Per-pixel white noise is a number no
// encoder can compress at any key: a 108-second master at crf 20
// measured 103 Mbps of it at the package default, and still 1111 MB
// keyed down to 5 of 40 (A5-2). A field hashed once, several pixels
// across, is grain the encoder can hold.
fn vnoise(p: vec2<f32>, seed: f32) -> f32 {
    let cell = floor(p);
    let f = smoothstep(vec2<f32>(0.0), vec2<f32>(1.0), fract(p));
    let a = hash(cell, seed);
    let b = hash(cell + vec2<f32>(1.0, 0.0), seed);
    let c = hash(cell + vec2<f32>(0.0, 1.0), seed);
    let d = hash(cell + vec2<f32>(1.0, 1.0), seed);
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

// Grain in log, where film's is: every pixel moved up or down by the same
// share of a stop whatever its level, so a highlight grains like a shadow,
// and a level past white stays past it. The field is hashed once and held;
// what moves is where it is read from - a small offset hashed from the
// frame's own number, so the plate steps to a new placement once a frame
// at a film rate and holds within it, a move the encoder follows rather
// than a new storm at every pixel. The same on every GPU for the same
// frame (see `hash`).
fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = sample(uv);
    let plate = uv * frame.size / 4.0;
    let frame_no = floor(frame.time * 24.0);
    let shift_x = hash(vec2<f32>(frame_no, 1.0), 3.7) * 4.0;
    let shift_y = hash(vec2<f32>(frame_no, 2.0), 9.1) * 4.0;
    let n = vnoise(plate + vec2<f32>(shift_x, shift_y), 7.31) - 0.5;
    return vec4<f32>(from_log(to_log(c.rgb) + vec3<f32>(n * params.amount * 0.008)), c.a);
}
