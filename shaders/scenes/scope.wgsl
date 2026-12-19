// Oscilloscope: the music's own triggered waveform as a crisp phosphor
// trace on near-black, auto-gained so real music fills the tube. The bass
// splits it into two traces and thickens them, the snare throws a short
// secondary trace across, and a soft focus drifts along the tube over a
// phrase. A light afterglow only (it was a 90% feedback mint-green wash).

fn wave_peak() -> f32 {
    var m = 0.0;
    for (var i = 0u; i < 64u; i++) {
        m = max(m, abs(u.wave[i / 4u][i % 4u]));
    }
    return m;
}

// Distance (screen units) from uv to the trace y = mid + wave(x) * amp.
fn trace_d(uv: vec2<f32>, mid: f32, amp: f32) -> f32 {
    let e = 1.0 / 128.0;
    let y = mid + wave(uv.x) * amp;
    let slope = (wave(uv.x + e) - wave(uv.x - e)) / (2.0 * e) * amp;
    return abs(uv.y - y) / sqrt(1.0 + slope * slope);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let px = 1.0 / u.res_y;

    // Afterglow: the last frame, dimmed hard so nothing builds up.
    var col = prev(uv) * 0.3;

    // Auto gain: the peak fills ~30% of the tube; quiet passages lift.
    let amp = min(4.0, 0.2 / max(wave_peak(), 0.03)) * (0.55 + 0.45 * rx_bass());
    let split = 0.13 * rx_bass();
    let thick = (1.2 + 2.2 * rx_bass()) * px;
    // The focus: brightest where it is, drifting along over 8 bars.
    let fx = 0.5 + 0.32 * sin(rx_beat() * PI / 16.0);
    let focus = 0.45 + 0.55 * exp(-(uv.x - fx) * (uv.x - fx) * 7.0);

    let ca = mix(vec3<f32>(0.25, 1.0, 0.55), palette(0.35 + u.hue), 0.35);
    let cb = mix(vec3<f32>(0.6, 0.9, 1.0), palette(0.75 + u.hue), 0.4);
    var tr = vec3<f32>(0.0);
    for (var k = 0; k < 2; k++) {
        let side = select(-1.0, 1.0, k == 1);
        let d = trace_d(uv, 0.5 + side * split, amp * side);
        let core = exp(-(d / thick) * (d / thick));
        let halo = exp(-d / (thick * 4.0)) * 0.1;
        tr += ca * (core * 1.3 + halo);
    }
    // The snare: a short trace at twice the scale, crossing the tube as the
    // hit decays.
    let sn = rx_snare();
    if sn > 0.02 {
        let at = 1.0 - sn;
        let d = trace_d(uv, 0.5, -amp * 1.6);
        let seg = exp(-(uv.x - at) * (uv.x - at) * 60.0);
        tr += cb * exp(-(d / thick) * (d / thick)) * seg * sn * 1.6;
    }
    col += tr * focus;

    // Graticule, drawn fresh every frame (never through the afterglow).
    let fresh = vec3<f32>(0.0);
    let gx = smoothstep(1.5 * px, 0.0, abs(fract(uv.x * 10.0 + 0.5) - 0.5) / 10.0);
    let gy = smoothstep(1.5 * px, 0.0, abs(fract(uv.y * 8.0 + 0.5) - 0.5) / 8.0);
    let grat = vec3<f32>(0.02, 0.05, 0.03) * max(gx, gy) + fresh;
    col = max(col - vec3<f32>(0.012), vec3<f32>(0.0)) + grat * 0.45;

    return vec4<f32>(finite(col), 1.0);
}
