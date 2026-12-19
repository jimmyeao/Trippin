// Hypno-disc: a classic spinning spiral, high contrast. Rotation rides the
// energy clock and swings back over phrases; the arm count changes only on
// an 8-bar phrase, morphing over a beat (a count that followed the energy
// redrew the whole disc whenever it stepped). The kick coils the spiral
// tighter and the snare twists it. Stares straight back at the crowd.

fn spiral(a: f32, r: f32, arms: f32, coil: f32, turn: f32) -> f32 {
    // Log spiral: angle + k*log(r) gives the classic hypnosis band.
    return sin((a + turn) * arms + log(r + 0.02) * coil);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    var p = centred(in.uv);
    p *= 1.0 - rx_kick() * 0.05; // breathe on the kick
    let r = length(p);
    let a = angle(p);

    // Direction: the spiral winds one way, then unwinds. Shape: it coils
    // tighter with the bass and on each kick; the snare gives it a twist.
    let turn = 4.0 * sin(u.clock4.x * 0.03) + u.clock4.x * 0.2 + 0.35 * rx_snare();
    let coil = 6.0 + 6.0 * u.pres4.x + 3.5 * rx_kick();
    let f = rx_formation(8.0, 3.0);
    let arms_now = 2.0 + f.x;
    let arms_was = 2.0 + (f.x + 2.0) % 3.0;
    let band = mix(spiral(a, r, arms_was, coil, turn), spiral(a, r, arms_now, coil, turn), f.y);
    let b = smoothstep(-0.3, 0.3, band);

    var col = mix(vec3<f32>(0.01), palette(band * 0.1 + r * 0.2 + u.hue), b);
    col *= exp(-r * 0.6);
    col += palette(0.5 + u.hue) * exp(-r * 9.0) * (0.4 + rx_kick() * 0.8);
    // Edge vignette.
    col *= smoothstep(1.5, 0.7, r);
    return vec4<f32>(col, 1.0);
}
