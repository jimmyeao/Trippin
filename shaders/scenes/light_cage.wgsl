// @title Light Cage
// @bloom 0.7
// Light cage: a polygon of glowing light bars in the dark throws shafts of light outward through haze, with dark shadow wedges between the bars; every four bars the cage morphs into a new shape (triangle, hexagon, square, pentagon, octagon), it pumps on the beat and swings round with the phrase.
// Analytic: for each pixel, the cage's outline is found along the ray
// from the centre (a regular polygon in polar form, two shapes blended
// in a morph), the position along that edge gives the bar or the gap,
// and the shafts are that bar pattern carried outward, softening with
// distance into a penumbra. Exact, so the shadows stay crisp.

const TAU2: f32 = 6.28318530718;

fn sides(k: i32) -> f32 {
    let i = ((k % 5) + 5) % 5;
    if (i == 0) { return 3.0; }
    if (i == 1) { return 6.0; }
    if (i == 2) { return 4.0; }
    if (i == 3) { return 5.0; }
    return 8.0;
}

// A regular n-gon of circumradius 1, first corner at angle 0: its radius
// along angle a, and the position along that edge (0..1, corner to corner).
fn poly(n: f32, a: f32) -> vec2<f32> {
    let sec = TAU2 / n;
    let ph = fract(a / sec) * sec - sec * 0.5;
    let r = cos(sec * 0.5) / cos(ph);
    let s = 0.5 + 0.5 * tan(ph) / tan(sec * 0.5);
    return vec2<f32>(r, s);
}

// Bars along an edge: `k` dashes with gaps between and at the corners;
// `b` the softness (edge units). 1 on a bar.
fn dashes(s: f32, k: f32, duty: f32, b: f32) -> f32 {
    let q = abs(fract(s * k) - 0.5) * 2.0; // 0 at a dash centre, 1 between
    return smoothstep(duty + b * k, duty - b * k, q);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    var p = centred(in.uv);
    p.y = -p.y;
    let calm = clamp(u.calm, 0.0, 1.0);

    // The shape: a new one every 4 bars (8 in breakdowns), morphing in over
    // a beat from the one before.
    let into_bar = u.bar_phase * 4.0;
    let bar = i32(floor((u.beat - into_bar) / 4.0 + 0.5));
    let span = select(4, 8, calm > 0.5);
    let blk = i32(floor(f32(bar) / f32(span)));
    let since = f32(bar - blk * span) * 4.0 + into_bar;
    let m = smoothstep(0.0, 1.0, since);
    let na = sides(blk - 1);
    let nb = sides(blk);

    // Swing round with the phrase, drifting on the energy clock.
    let ang = 0.5 * sin(u.flow * 0.19635) + 0.05 * u.clock4.x + 1.5708;
    // Pump: the beat's envelope (the bar's one biggest) and the kick.
    let ph = u.beat_phase;
    let env = smoothstep(0.0, 0.07, ph) * exp(-3.2 * ph) * select(0.6, 1.0, into_bar < 1.0);
    let pump = (0.1 * env + 0.05 * kick_swell()) * (1.0 - calm) + 0.03 * sin(u.flow * 0.3927) * calm;
    let R = 0.3 * (1.0 + pump);

    let r = length(p);
    let a = angle(p) - ang;
    let pa = poly(na, a);
    let pb = poly(nb, a);
    let rr = R * mix(pa.x, pb.x, m);
    let s = mix(pa.y, pb.y, m);
    let n = mix(na, nb, m);
    let edge = 2.0 * R * sin(3.14159 / n);   // edge length
    // Bars per edge: 3 on a triangle, fewer on many-sided shapes.
    let k = max(1.0, floor(9.0 / n + 0.5));
    // The mids open and close the gaps: the shafts widen and narrow.
    let duty = 0.62 + 0.18 * clamp(u.lvl4.y * 1.3, 0.0, 1.0);

    // Colour round the cage, mirrored so the palette has no seam.
    let ct = u.hue + 0.12 + 0.3 * (0.5 + 0.5 * cos(a + 0.6));
    let c0 = palette(ct);
    let tint = c0 * c0 * 1.5 + vec3<f32>(0.02);

    var col = vec3<f32>(0.0);
    // Shafts: outside the cage, the bar pattern carried outward, its edges
    // softening with distance; haze breaks it up a little, drifting out.
    let dout = r - rr;
    if (dout > 0.0) {
        let soft = 0.004 + dout * 0.05;
        let lit = dashes(s, k, duty, soft / max(edge, 1e-3));
        let haze = 0.75 + 0.5 * fbm(vec2<f32>(a * 3.0, dout * 3.0 - u.flow * 0.25));
        let fall = exp(-dout * mix(2.2, 1.4, calm)) * smoothstep(0.0, 0.02, dout);
        col += tint * lit * haze * fall * (0.55 + 0.25 * u.lvl4.x);
    }
    // The bars themselves: rounded tubes, white-hot core in a coloured glow.
    let along = (abs(fract(s * k) - 0.5) * 2.0 - duty) * edge / (2.0 * k);
    let across = abs(r - rr) * cos(3.14159 / n);
    let th = 0.009;
    let d = length(vec2<f32>(max(along, 0.0), across)) - th;
    let core = smoothstep(0.002, -0.001, d);
    col += (tint * 1.4 + vec3<f32>(0.35)) * core;
    col += tint * exp(-max(d, 0.0) / 0.012) * 0.45;
    // Inside the cage: dark, a faint fill so it isn't a hole.
    col += tint * 0.015 * smoothstep(rr, 0.0, r);
    return vec4<f32>(col, 1.0);
}
