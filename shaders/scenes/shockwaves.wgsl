// Shockwaves: sharp rings rolling out from a centre that drifts over the
// phrase: one per beat while the drums play (fading over four beats, a
// bright edge and a trailing glow, a dark middle), a flare on the newest
// when a kick really lands (its own ring, thrown out as the hit decays), and snares fire smaller rings from two points
// either side. No feedback: it built up into a turquoise wash.

// A ring of radius r at distance l: a crisp outer edge, a glow trailing in.
fn ring(l: f32, r: f32, px: f32) -> f32 {
    let d = r - l;
    let edge = exp(-max(-d, 0.0) / (1.5 * px));
    let trail = select(1.0, exp(-d * 24.0), d > 0.0);
    return edge * trail;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let p = centred(in.uv);
    let px = 1.0 / u.res_y;
    let b = rx_beat();
    // The centre wanders slowly over 8 bars.
    let c = vec2<f32>(0.18 * sin(b * PI / 16.0), 0.08 * sin(b * PI / 24.0));
    let l = length(p - c);

    var col = vec3<f32>(0.004, 0.004, 0.01);
    let drums = (1.0 - u.calm) * smoothstep(0.05, 0.35, u.pres4.x);
    for (var k = 0; k < 4; k++) {
        let age = fract(b) + f32(k);              // beats since this ring left
        let r = 0.04 + 0.28 * age;                // a steady roll outward
        let fade = exp(-age * 0.9) * smoothstep(0.0, 0.12, age);
        var lv = fade * drums * 0.55;
        let hue = hash21(vec2<f32>(floor(b) - f32(k), u.seed)) * 0.35;
        col += palette(hue + u.hue) * ring(l, r, px) * lv;
    }
    // The kick's own ring: thrown out from the centre as the hit decays,
    // brightest the instant it lands (the beat rings fade in, so they
    // can't carry the kick).
    let kk = rx_kick();
    if kk > 0.02 {
        let r = 0.06 + 0.5 * (1.0 - kk);
        col += mix(palette(0.1 + u.hue), vec3<f32>(1.0), 0.3) * ring(l, r, px) * kk * 1.8;
    }
    // Snare rings: grow as the hit decays, from two points either side.
    let sn = rx_snare();
    if sn > 0.02 {
        for (var i = 0; i < 2; i++) {
            let side = select(-1.0, 1.0, i == 1);
            let o = c + vec2<f32>(side * (0.35 + 0.15 * rx_bass()), 0.0);
            let r = 0.03 + 0.22 * (1.0 - sn);
            col += palette(0.6 + u.hue) * ring(length(p - o), r, px) * sn * sn * 0.9;
        }
    }
    // A faint heart, swelling with the bass.
    col += palette(u.hue + 0.5) * exp(-l * 14.0) * (0.08 + 0.3 * rx_bass());
    return vec4<f32>(finite(col), 1.0);
}
