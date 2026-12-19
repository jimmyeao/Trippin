// @title Moiré
// Two ring gratings sliding against each other in one big disc on black:
// classic moiré interference. The bass pushes the two centres apart, the
// snare widens the bright seam between them, and the pair orbits one way
// and then back over a phrase. Gratings are coarse and filtered where
// they get finer than a pixel (it was a full-frame high-frequency field).

fn grating(d: f32, freq: f32, ph: f32) -> f32 {
    let x = d * freq - ph;
    let w = fwidth(x);
    // Fade the grating out where a cycle gets near a pixel wide.
    return sin(x) * clamp(1.0 - w / 2.5, 0.0, 1.0);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    var p = centred(in.uv);
    let b = rx_beat();
    // The pair orbits, swinging back over 8 bars.
    p = rot(1.1 * sin(b * PI / 16.0) + 0.05 * u.clock4.x) * p;

    let sep = 0.08 + 0.3 * rx_bass();
    let d1 = length(p - vec2<f32>(sep, 0.0));
    let d2 = length(p + vec2<f32>(sep, 0.0));
    let freq = 55.0;
    let m = grating(d1, freq, u.clock4.x * 1.2) * grating(d2, freq, -u.clock4.z * 0.8) * 0.5 + 0.5;
    let band = smoothstep(0.35, 0.85, m);
    let seam = exp(-abs(d1 - d2) * (14.0 - 9.0 * rx_snare()));

    let r = length(p);
    let disc = smoothstep(0.86, 0.82, r);
    var col = vec3<f32>(0.006, 0.006, 0.014);
    col += palette(r * 0.3 + u.hue) * band * disc * (0.35 + 0.6 * u.energy);
    col += palette(0.5 + u.hue) * seam * disc * (0.12 + 0.5 * rx_kick());
    // A thin rim, so the disc reads as an object.
    col += palette(0.8 + u.hue) * exp(-abs(r - 0.84) * 240.0) * 0.35;
    return vec4<f32>(finite(col), 1.0);
}
