// Radial ray fan spinning slowly — big top-of-drop look. Twelve rays
// always (a count that stepped with energy re-spaced the whole fan): the
// kick throws them longer, the bass fattens them, the snare splits
// alternate rays apart, and a build draws them in tight before the drop
// flings them wide.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    var p = centred(in.uv);
    let r = length(p);
    let a = angle(p);

    let rays = 12.0;
    // Direction: the rays spin one way, then back; energy sets pace.
    let spin = 3.0 * sin(u.clock4.x * 0.03) + u.clock4.x * 0.1;
    let k = floor((a + spin) * rays / PI);
    let alt = select(-1.0, 1.0, k - 2.0 * floor(k / 2.0) > 0.5);
    // Shape: the snare pushes every other ray a little round.
    let sa = a + spin + alt * 0.05 * rx_snare();
    let ray = abs(fract(sa * rays / PI) - 0.5);
    // Shape: rays fatten with the bass; a build narrows them.
    let width = (0.2 + rx_bass() * 0.25) * (1.0 - 0.45 * rx_tension()) + 0.1 * rx_impact();
    let beam = smoothstep(width, width * 0.35, ray);

    // Reach: the kick and the drop throw the rays further out.
    let reach = 1.0 + 0.9 * rx_kick() + 1.2 * rx_impact() - 0.3 * rx_tension();
    let fade = exp(-r * (1.2 - u.intensity * 0.5) / reach);
    let core = exp(-r * 6.0) * (0.5 + rx_kick() * 0.8);

    var col = vec3<f32>(0.01, 0.008, 0.02);
    let c1 = palette(u.hue);
    let c2 = palette(0.35 + u.hue);
    col += mix(c1, c2, fract(sa * rays / PI * 0.5)) * beam * fade * (0.4 + u.energy * 1.4);
    col += c2 * core;
    // A ring the kick sends out (none when there's no kick).
    col += c1 * exp(-abs(r - u.beat_phase * 1.6) * 20.0) * rx_kick() * 0.4;
    return vec4<f32>(col, 1.0);
}
