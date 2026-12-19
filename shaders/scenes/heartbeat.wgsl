// @title Heartbeat
// @bloom 0.8
// @no-dancer
// Heartbeat: a neon ECG trace sweeping across a dark monitor, one heartbeat on every beat; the spike is the kick, a second blip the snare, and in breakdowns the line sinks to a slow breath until the drop jolts it back.
// The pen sweeps two bars a screen on the smooth beat clock; the trace it
// leaves is last frame's (prev) fading, erased just ahead of the pen like a
// real monitor. Each frame draws the stretch of curve the pen covered
// analytically (x -> the beat it was drawn at), so a spike is never missed
// between frames.

const SWEEP: f32 = 8.0;      // beats per screen
const SCALE: f32 = 0.26;     // trace height, share of the screen

fn g(x: f32, s: f32) -> f32 {
    let q = x / s;
    return exp(-q * q);
}

// One beat of ECG at beat phase ph (the kick at 0): q dip, R spike, S dip,
// T wave, a P wave before the next beat, and the snare's blip on the 2-and-4.
fn complex(ph: f32, amp: f32, wide: f32, snare: f32, odd: f32) -> f32 {
    var y = 0.0;
    for (var k = 0; k < 2; k++) {
        let p = ph - f32(k);
        y += amp * (g(p - 0.05 * wide, 0.022 * wide) - 0.22 * g(p - 0.012, 0.016 * wide) - 0.38 * g(p - 0.1 * wide, 0.022 * wide));
    }
    y += 0.16 * (0.5 + amp) * g(ph - 0.32, 0.06);
    y += 0.09 * g(ph - 0.86, 0.035);
    y += snare * odd * 0.4 * (g(ph - 0.5, 0.02) - 0.4 * g(ph - 0.55, 0.02));
    return y;
}

// The trace's height (screen heights, up positive) at beat b.
fn trace(b: f32) -> f32 {
    let calm = clamp(u.calm, 0.0, 1.0);
    let kick = max(u.hits4.x, u.lvl4.x * 0.8);
    let amp = (0.45 + 0.75 * kick) * (0.8 + 0.25 * u.intensity);
    // Busier music widens the complex a touch, as a racing heart does.
    let wide = 1.0 + 0.35 * u.pres4.y;
    let odd = select(0.0, 1.0, (i32(floor(b)) & 1) == 1);
    let beat = complex(fract(b), amp, wide, clamp(u.hits4.y * 1.4, 0.0, 1.0), odd);
    // Breakdowns: a slow breath, two bars a cycle, and a faint tremor.
    let breath = 0.12 * sin(b * 0.7854) * (0.6 + 0.4 * u.pres4.x) + 0.015 * sin(b * 41.0) * u.lvl4.z;
    return mix(beat, breath, calm) * (0.85 + 0.15 * u.lvl4.y);
}

fn grid(uv: vec2<f32>) -> vec3<f32> {
    let p = uv * vec2<f32>(16.0 * aspect() / 1.7778, 9.0);
    let fine = uv * vec2<f32>(80.0 * aspect() / 1.7778, 45.0);
    let px = 1.0 / u.res_y;
    let l = max(smoothstep(0.03, 0.0, abs(fract(p.x) - 0.5) - 0.47), smoothstep(0.03, 0.0, abs(fract(p.y) - 0.5) - 0.47));
    let lf = max(smoothstep(0.08, 0.0, abs(fract(fine.x) - 0.5) - 0.46), smoothstep(0.08, 0.0, abs(fract(fine.y) - 0.5) - 0.46));
    let v = 1.0 - 0.6 * length(uv - 0.5);
    return palette(u.hue + 0.55) * (l * 0.012 + lf * 0.004) * v + px * 0.0;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let margin = 0.03;
    let x = (uv.x - margin) / (1.0 - 2.0 * margin);
    let beats_per_s = max(u.bpm, 40.0) / 60.0;
    let db = clamp(u.dt, 0.0, 0.1) * beats_per_s;
    let pen = fract(u.flow / SWEEP);
    let span = db / SWEEP;
    // How far behind the pen this column is (screen widths, wrapping).
    let dx = fract(pen - x + 1.0);
    let bg = grid(uv);

    // The phosphor trail: last frame, fading over about a sweep; blanked
    // just ahead of the pen.
    let fade = exp(-clamp(u.dt, 0.0, 0.1) * 0.45);
    var col = max(prev(uv) * fade, bg);
    let ahead = fract(x - pen + 1.0);
    if (ahead < 0.035 || x < 0.0 || x > 1.0) {
        col = bg;
    }

    let calm = clamp(u.calm, 0.0, 1.0);
    let tint_t = u.hue + 0.12 + 0.1 * sin(u.flow * 0.098);
    let c0 = palette(tint_t);
    let tint = c0 * c0 * 1.6 + vec3<f32>(0.05);
    let thick = 1.2 + 1.6 * u.lvl4.x + 0.8 * u.intensity;

    // New ink: the curve over the stretch the pen covered this frame.
    if (x >= 0.0 && x <= 1.0 && dx <= span * 1.5 + 0.002) {
        // Nearest point on the curve: a short polyline either side of this
        // column, in pixels (a slope estimate breaks on the spike's walls).
        let w_px = u.res_x * (1.0 - 2.0 * margin);
        let here = vec2<f32>(uv.x * u.res_x, uv.y * u.res_y);
        var d = 1e9;
        var prev_p = vec2<f32>(0.0);
        for (var k = -6; k <= 6; k++) {
            let ox = f32(k) * 1.5;
            let bk = u.beat - (dx - ox / w_px) * SWEEP;
            let pk = vec2<f32>(here.x + ox, (0.5 - trace(bk) * SCALE) * u.res_y);
            if (k > -6) {
                let ab = pk - prev_p;
                let t = clamp(dot(here - prev_p, ab) / max(dot(ab, ab), 1e-4), 0.0, 1.0);
                d = min(d, length(here - prev_p - ab * t));
            }
            prev_p = pk;
        }
        let core = smoothstep(thick + 1.0, thick - 0.5, d);
        let halo = exp(-d / (5.0 + 4.0 * u.lvl4.x)) * 0.16;
        col += tint * (core * 1.2 + halo) * (1.0 - 0.35 * calm);
    }

    // The pen's head: a hot dot riding the curve.
    let hy = 0.5 - trace(u.beat) * SCALE;
    let hp = vec2<f32>((margin + pen * (1.0 - 2.0 * margin)) * aspect(), hy);
    let dh = length(vec2<f32>(uv.x * aspect(), uv.y) - hp) * u.res_y;
    col += (tint + vec3<f32>(0.5)) * (exp(-dh / 3.0) * 1.5 + exp(-dh / 18.0) * 0.25);

    return vec4<f32>(finite(col), 1.0);
}
