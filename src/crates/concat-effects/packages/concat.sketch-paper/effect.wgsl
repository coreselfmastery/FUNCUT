struct Params { amount: f32 }

// The grain's field: value noise - one hashed value every four pixels
// across and down, smoothly mixed between the corners, never a fresh
// random number at every pixel. Per-pixel white noise is a number no
// encoder can compress at any key: a 108-second master at crf 20
// measured 103 Mbps of it at the film-grain package's default, and a
// keyed whisper still 1111 MB (A5-2). A field hashed once, several
// pixels across, is grain the encoder can hold.
fn vnoise(p: vec2<f32>, seed: f32) -> f32 {
    let cell = floor(p);
    let f = smoothstep(vec2<f32>(0.0), vec2<f32>(1.0), fract(p));
    let a = hash(cell, seed);
    let b = hash(cell + vec2<f32>(1.0, 0.0), seed);
    let c = hash(cell + vec2<f32>(0.0, 1.0), seed);
    let d = hash(cell + vec2<f32>(1.0, 1.0), seed);
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = sample(uv);
    let k = params.amount / 100.0;
    let plate = uv * frame.size / 4.0;
    let frame_no = floor(frame.time * 24.0);
    let shift_x = hash(vec2<f32>(frame_no, 1.0), 3.7) * 4.0;
    let shift_y = hash(vec2<f32>(frame_no, 2.0), 9.1) * 4.0;
    let g = vnoise(plate + vec2<f32>(shift_x, shift_y), 7.31) - 0.5;
    let l = luma(c.rgb);
    var out_c = mix(c.rgb, vec3<f32>(0.93, 0.91, 0.86), 0.85 * k);
    out_c += vec3<f32>(g * 0.04 * k);
    out_c = mix(c.rgb, out_c, k);
    let shade = mix(1.0, 0.55 + l * 0.45, k);
    return vec4<f32>(out_c * shade, c.a);
}
