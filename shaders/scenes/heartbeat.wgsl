// @title Heartbeat
// @bloom 0.55
// @no-dancer
// Heartbeat: a single neon heart-monitor line drawn across black, the pen sweeping a screen every two beats with one heartbeat in the middle; the spike's height is the kick, the snare lifts the wave after it, and in breakdowns the line slows to a gentle breath until the drop jolts it back.
// The pen rides the beat count (two beats a screen, the heartbeat's spike
// on the even beat at screen centre). Its trace is last frame's (prev),
// fading over about a beat and a half, so each heartbeat keeps the shape
// the music gave it; each frame draws the stretch the pen covered as a
// short polyline, so a spike is never missed between frames. Colour runs
// along the screen through the palette, so the tail and the pen differ.

const SWEEP: f32 = 2.0;      // beats per screen
const SCALE: f32 = 0.24;     // trace height, share of the screen

fn g(x: f32, s: f32) -> f32 {
    let q = x / s;
    return exp(-q * q);
}

// The trace's height (screen heights, up positive) at beat b. One heartbeat
// every two beats, its R spike on the even beat.
fn trace(b: f32) -> f32 {
    let calm = clamp(u.calm, 0.0, 1.0);
    let kick = max(u.hits4.x, u.lvl4.x * 0.8);
    let amp = (0.55 + 0.7 * kick) * (0.85 + 0.2 * u.intensity);
    let wide = 1.0 + 0.3 * u.pres4.y;
    let ph = fract(b * 0.5 + 0.25) * 2.0 - 0.5; // -0.5..1.5, R spike at 0
    var y = amp * (g(ph - 0.03 * wide, 0.028 * wide) - 0.2 * g(ph + 0.05 * wide, 0.025 * wide)
        - 0.32 * g(ph - 0.1 * wide, 0.03 * wide));
    // T wave, lifted by the snare (the odd beat itself falls on the screen
    // wrap, where a blip left stubs at both edges).
    let snare = clamp(u.hits4.y * 1.3, 0.0, 1.0);
    y += (0.13 * (0.6 + amp) + 0.12 * snare) * g(ph - 0.42, 0.09);
    y += 0.07 * g(ph + 0.3, 0.05);                  // P wave
    // Breakdowns: a slow breath over two bars.
    let breath = 0.1 * sin(b * 0.7854) * (0.6 + 0.4 * u.pres4.x);
    return mix(y, breath, calm);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let x = uv.x;
    let beats_per_s = max(u.bpm, 40.0) / 60.0;
    let db = clamp(u.dt, 0.0, 0.1) * beats_per_s;
    let pen = fract(u.beat / SWEEP + 0.5);
    let span = db / SWEEP;
    let dx = fract(pen - x + 1.0); // screen widths behind the pen

    // The trail: last frame fading over about a beat and a half (two in
    // breakdowns), blanked just ahead of the pen.
    let calm = clamp(u.calm, 0.0, 1.0);
    let fade = exp(-db * mix(1.9, 1.0, calm));
    var col = prev(uv) * fade;
    let ahead = fract(x - pen + 1.0);
    if (ahead < 0.02) {
        col = vec3<f32>(0.0);
    }

    // Colour along the screen: the palette's run, saturated.
    let c0 = palette(u.hue + 0.05 + x * 0.32);
    let tint = c0 * c0 * 1.4 + vec3<f32>(0.03);
    let thick = 1.0 + 0.8 * u.lvl4.x;

    // New ink: the curve over the stretch the pen covered this frame.
    let w_px = u.res_x;
    if (dx <= span * 1.5 + 0.002) {
        let here = vec2<f32>(uv.x * u.res_x, uv.y * u.res_y);
        var d = 1e9;
        var prev_p = vec2<f32>(0.0);
        for (var k = -10; k <= 10; k++) {
            let ox = f32(k) * 1.5;
            let bk = u.beat - (dx - ox / w_px) * SWEEP;
            let pk = vec2<f32>(here.x + ox, (0.5 - trace(bk) * SCALE) * u.res_y);
            if (k > -10) {
                let ab = pk - prev_p;
                let t = clamp(dot(here - prev_p, ab) / max(dot(ab, ab), 1e-4), 0.0, 1.0);
                d = min(d, length(here - prev_p - ab * t));
            }
            prev_p = pk;
        }
        let core = smoothstep(thick + 0.9, thick - 0.4, d);
        let halo = exp(-d / 3.5) * 0.2;
        col = max(col, tint * (core * 1.1 + halo));
    }

    // The pen's head: a hot point and a soft coloured glow, drawn along
    // the stretch it swept this frame (a dot a frame left a row of beads).
    let asp = aspect();
    let pen0 = max(pen - span, 0.0);
    let q = vec2<f32>(uv.x * asp, uv.y);
    var dh = 1e9;
    var hp = vec2<f32>(0.0);
    for (var k = 0; k <= 6; k++) {
        let pk = mix(pen0, pen, f32(k) / 6.0);
        let hk = vec2<f32>(pk * asp, 0.5 - trace(u.beat - (pen - pk) * SWEEP) * SCALE);
        if (k > 0) {
            let hs = hk - hp;
            let ht = clamp(dot(q - hp, hs) / max(dot(hs, hs), 1e-8), 0.0, 1.0);
            dh = min(dh, length(q - hp - hs * ht) * u.res_y);
        }
        hp = hk;
    }
    let glow = 0.12 + 0.18 * u.lvl4.x;
    var head = (tint * 0.8 + vec3<f32>(0.45)) * smoothstep(thick + 1.2, thick - 0.3, dh)
        + tint * exp(-dh / 40.0) * glow;
    head *= smoothstep(0.0, 0.01, pen) * smoothstep(1.0, 0.99, pen);
    // Max, not add: the trail keeps the head's glow as a fading band along
    // the line (as the phosphor does) without piling it up frame on frame.
    return vec4<f32>(finite(max(col, head)), 1.0);
}
