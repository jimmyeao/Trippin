// @heavy — 2026 tier. @bloom 0.85 @tonemap agx @no-dancer
// Festival main stage from inside the crowd: a giant LED wall, truss towers
// and a roof rig firing beams up into the night haze, flame jets along the
// stage lip on the big moments, and the crowd in front — heads and raised
// hands in backlit silhouette, rim-lit by the stage.
// Beams use the same closed-form Gaussian-tube scattering as warehouse_haze.
// The rig stays fixed. The music moves light, screen graphics and the crowd.

const N_BEAMS: i32 = 12;
const STAGE_Z: f32 = 28.0;
const ROOF_Y: f32 = 17.0;

fn beam_pos(i: i32) -> vec3<f32> {
    return vec3<f32>((f32(i) - 5.5) * 2.4, ROOF_Y - 0.4, STAGE_Z - 1.0);
}

fn beam_dir(i: i32) -> vec3<f32> {
    let fi = f32(i);
    let side = fi - 5.5;
    let ph = rx_beat() * 0.125;
    let form = 0.5 + 0.5 * sin(u.clock4.x * 0.03125 * PI + 1.0);
    // Up-and-out fan over the crowd, sweeping; or a mirrored crossing.
    // Shape: the fan opens wider with mid presence.
    let fan = side * (0.05 + 0.08 * rx_mids()) + sin(ph * TAU * 0.5) * 0.35;
    let cross = sin(ph * TAU + fi * 0.2) * 0.45 * sign(side);
    let pan = mix(fan, cross, form) + side * 0.042 * rx_kick();
    let tilt = -0.35 + 0.3 * sin(ph * TAU * 0.5 + fi * 0.5);   // negative = up
    return normalize(vec3<f32>(sin(pan), -sin(tilt), -cos(pan) * cos(tilt)));
}

fn beam_col(i: i32) -> vec3<f32> {
    // Alternate two palette colours across the rig, like a real show.
    return palette(select(0.15, 0.6, (i & 1) == 1) + f32(i) * 0.01);
}

fn beam_power(i: i32) -> f32 {
    let s = spec_eased(f32(i % 6) / 6.0 * 0.8 + 0.05);
    return (0.48 + 0.8 * s) * (0.55 + 0.45 * rx_mids());
}

fn box_t(ro: vec3<f32>, rd: vec3<f32>, c: vec3<f32>, h: vec3<f32>) -> f32 {
    let inv = 1.0 / rd;
    let t0 = (c - h - ro) * inv;
    let t1 = (c + h - ro) * inv;
    let tn = max(max(min(t0.x, t1.x), min(t0.y, t1.y)), min(t0.z, t1.z));
    let tf = min(min(max(t0.x, t1.x), max(t0.y, t1.y)), max(t0.z, t1.z));
    return select(-1.0, tn, tn < tf && tn > 0.0);
}

// What the LED wall is playing: a slow palette tunnel with spectrum rings.
// --- What the screens play -----------------------------------------------
// n: screen coords, x ±aspect, y −1..1 (up). Three audio-driven programmes.

// A: a tunnel that punches in on every kick, rings lit by their own band.
fn prog_tunnel(n: vec2<f32>) -> vec3<f32> {
    let punch = 1.0 - 0.22 * rx_kick();
    let r = length(n) * punch;
    let a = angle(n);
    let z = 1.0 / max(r, 0.04) + u.clock4.x * 0.5;
    let band = spec_eased(0.5-0.5*cos(z * TAU * 0.1));
    let rings = (1.0-smoothstep(0.0,0.33,abs(fract(z*0.5)-0.5))) * (0.3 + 1.4 * band * band);
    let spokes = smoothstep(0.85, 1.0, sin(a * 8.0 + z * 0.4 + rx_beat() * TAU * 0.25)) * (0.3 + rx_hats());
    var col = palette(z * 0.05 + a / TAU) * (rings + spokes * 0.4) * smoothstep(0.0, 0.25, r);
    col += palette(0.5) * exp(-r * (7.0 - 4.0 * rx_bass())) * 1.5;
    return col;
}

// B: a mirrored spectrum analyser with falling peak caps and a floor mirror.
fn prog_bars(n: vec2<f32>) -> vec3<f32> {
    let cols = 24.0;
    let x = abs(n.x) * 0.5;                             // mirrored about centre
    let id = floor(x * cols);
    let f = fract(x * cols);
    let v = spec_eased(id / cols * 0.9);
    let hgt = 0.06 + 1.32 * v + 0.37 * rx_kick() * (1.0-x);
    let y = n.y + 0.85;                                 // bars stand on y = −0.85
    let bar = 1.0 - smoothstep(0.35, 0.45, abs(f - 0.5));
    let lit = step(0.0, y) * step(y, hgt) * bar;
    let seg = smoothstep(0.1, 0.25, fract(y * 18.0));   // LED segments
    let cap = (1.0 - smoothstep(0.0, 0.03, abs(y - hgt - 0.05))) * bar;
    let refl = step(y, 0.0) * step(-hgt * 0.5, y) * bar * 0.25 * (1.0 + y / max(hgt * 0.5, 0.01));
    let c = palette(id / cols * 0.8 + y * 0.15);
    var col = c * (lit * seg * 1.4 + refl) + vec3<f32>(1.0) * cap * 1.2;
    col += c * 0.05 * exp(-abs(y - hgt) * 4.0) * step(0.0, y);
    return col * (0.85 + 0.3 * rx_mids());
}

// C: an oscilloscope of the live waveform, with a shockwave ring per kick.
fn prog_scope(n: vec2<f32>) -> vec3<f32> {
    let x = n.x * 0.25 + 0.5;
    let w = wave_eased(x) * (0.82 + 0.38 * rx_kick());
    let d = abs(n.y - w * 0.8);
    var col = palette(0.1 + x * 0.6) * (exp(-d * 60.0) * 2.0 + exp(-d * 8.0) * 0.35);
    let phase = fract(rx_beat());
    let ring_r = phase * 2.2;
    let ring = exp(-abs(length(n) - ring_r) * 18.0) * (1.0 - phase) * smoothstep(0.0,0.10,phase) * rx_kick();
    col += palette(0.6) * ring * 1.5;
    // Grid.
    let g = abs(fract(n * 4.0) - 0.5);
    col += vec3<f32>(0.03, 0.05, 0.05) * smoothstep(0.47, 0.5, max(g.x, g.y));
    return col;
}

fn prog(k: i32, n: vec2<f32>) -> vec3<f32> {
    // Four cues (tunnel, bars, scope, bars) tile the beat-clock wrap.
    let m = ((k % 4) + 4) % 4;
    if m == 0 {
        return prog_tunnel(n);
    }
    if m == 1 || m == 3 {
        return prog_bars(n);
    }
    return prog_scope(n);
}

// Programme changes every 16 beats with a one-beat crossfade; `shift` lets
// the side screens run a different programme from the main wall.
fn wall_video_n(n: vec2<f32>, shift: i32) -> vec3<f32> {
    let slot = rx_beat() / 16.0;
    let k = i32(floor(slot)) + shift;
    let fade = smoothstep(15.0 / 16.0, 1.0, fract(slot));
    var col = prog(k, n);
    if fade > 0.0 {
        col = mix(col, prog(k + 1, n), fade);
    }
    return col * (0.92 + 0.25 * rx_mids());
}

fn wall_video(q: vec2<f32>) -> vec3<f32> {
    return wall_video_n((q - vec2<f32>(0.0, 8.5)) / 6.5, 0);
}

fn sky(rd: vec3<f32>) -> vec3<f32> {
    let h = max(rd.y, 0.0);
    return mix(vec3<f32>(0.012, 0.01, 0.022), vec3<f32>(0.002, 0.002, 0.006), sqrt(h));
}

fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
    return mix(b, a, h) - k * h * (1.0 - h);
}

fn seg(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h);
}

// One person in local units (1 = shoulder width-ish; y DOWN, 0 = shoulder
// line). Returns (distance, phone-screen emission).
fn person(q: vec2<f32>, h1: f32, h2: f32, h3: f32) -> vec2<f32> {
    let hw = 0.9 + 0.25 * h3;                        // build
    // Head: slightly tall ellipse; some have a bun, cap or long hair.
    let hq = q - vec2<f32>((h1 - 0.5) * 0.08, -0.78);
    var head = length(hq * vec2<f32>(1.0, 0.86)) - 0.26;
    let style = fract(h3 * 7.3);
    if style < 0.25 {
        head = smin(head, length(hq - vec2<f32>(0.05, -0.27)) - 0.11, 0.06);       // bun
    } else if style < 0.45 {
        head = smin(head, max(abs(hq.x) - 0.3, abs(hq.y + 0.12) - 0.05), 0.04);   // cap brim
    } else if style < 0.7 {
        head = smin(head, max(abs(hq.x) - 0.24, abs(hq.y - 0.28) - 0.3) - 0.04, 0.1); // long hair
    }
    let neck = seg(q, vec2<f32>(0.0, -0.55), vec2<f32>(0.0, -0.3)) - 0.1;
    // Sloped shoulders and a torso that widens slightly downward.
    let sh = seg(q, vec2<f32>(-0.36 * hw, -0.12), vec2<f32>(0.36 * hw, -0.12)) - 0.17;
    let torso = max(abs(q.x) - 0.42 * hw - max(q.y, 0.0) * 0.08, -(q.y + 0.1)) - 0.04;
    var d = smin(smin(head, neck, 0.07), smin(sh, torso, 0.1), 0.1);
    var phone = 0.0;
    // The same people keep their hands, even across a quiet passage.
    // Sweep each arm up through the shoulder instead of switching it on.
    let ups = h2 + 0.24 * rx_mids() + 0.20 * rx_impact();
    for (var a = 0; a < 2; a++) {
        let side = select(-1.0, 1.0, a == 1);
        if h2 < 0.37 + f32(a) * 0.30 {
            continue;
        }
        let raised = smoothstep(0.56,1.0,ups-0.14*f32(a));
        let sw = sin((rx_beat()+0.5*floor(h1*4.0)+f32(a))*PI)*0.22*raised;
        let tilt = 2.65 - 2.22*raised;
        let s0 = vec2<f32>(side * 0.4 * hw, -0.15);
        let el = s0 + vec2f(side*sin(tilt),-cos(tilt))*0.62;
        // Fold the forearm inward on the way down. Outstretched arms
        // would reach beyond the neighbouring cells sampled by crowd().
        let bend = side*(0.10-0.30*tilt)+sw;
        let hand = el + vec2f(sin(bend),-cos(bend))*(0.59+0.14*h3);
        let arm = min(seg(q, s0, el) - 0.1, seg(q, el, hand) - 0.075);
        d = smin(d, arm, 0.05);
        d = min(d, length(q - hand - vec2<f32>(0.0, -0.06)) - 0.1);
        // Phone held up: a small glowing screen.
        if a == 1 && fract(h1 * 13.1) > 0.72 {
            let pq = q - hand - vec2<f32>(0.0, -0.2);
            let scr = max(abs(pq.x) - 0.08, abs(pq.y) - 0.13);
            d = min(d, scr);
            phone = 1.0 - smoothstep(-0.02, 0.01, scr + 0.015);
        }
    }
    return vec2<f32>(d, phone);
}

// The crowd, composited over `col` in screen space: five parallax rows,
// back (small, hazy, stage-tinted) to front (big, black, slightly soft),
// everyone bouncing on the beat with their own timing, top edges rim-lit by
// the stage, some phones up.
fn crowd(p: vec2<f32>, sway: f32, col_in: vec3<f32>, rim_c: vec3<f32>) -> vec3<f32> {
    if p.y < 0.42 { return col_in; }
    var col = col_in;
    for (var row = 0; row < 5; row++) {
        let fr = f32(row) / 4.0;
        let scale = mix(0.054, 0.275, fr * fr);
        // Keep heads below the wall. Only an occasional raised hand
        // reaches its bottom edge, even with all five rows in view.
        let base = mix(0.615, 1.09, fr);
        let x = (p.x + sway * (0.2 + fr * 0.8) + f32(row) * 0.37) / (scale * 1.05);
        var d = 1e3;
        var ph = 0.0;
        var d_up = 1e3;
        let e = 2.5 / (u.res_y * scale);               // ~2.5 px in local units
        for (var k = -1; k <= 1; k++) {
            let cell = floor(x) + f32(k);
            let h1 = hash21(vec2<f32>(cell, f32(row) * 13.0));
            let h2 = hash21(vec2<f32>(cell, f32(row) * 29.0 + 3.0));
            let h3 = hash21(vec2<f32>(cell, f32(row) * 7.0 + 11.0));
            let beat = rx_beat()+0.5*floor(h1*2.0);
            let bounce = -(0.5+0.5*cos(TAU*beat))*(0.035+0.09*h2)*(0.4+rx_bass());
            let lx = x - cell - 0.5 - (h1 - 0.5) * 0.45;
            let ly = (p.y - base) / scale + (h3 - 0.5) * 0.3 - bounce;
            let r = person(vec2<f32>(lx, ly), h1, h2, h3);
            d = min(d, r.x);
            ph = max(ph, r.y);
            d_up = min(d_up, person(vec2<f32>(lx, ly - e * 1.7), h1, h2, h3).x);
        }
        // Front row slightly out of focus.
        let soft = e * mix(0.6, 1.25, fr * fr);
        let cov = 1.0 - smoothstep(-soft, soft, d);
        // Rim: inside now, outside a few pixels up → a top-facing edge.
        // Both conditions must hold outright — in the anti-aliased band both
        // terms sit near 0.5 and would outline every edge.
        let rim = (1.0 - smoothstep(-soft, 0.0, d)) * smoothstep(0.0, soft, d_up);
        // The light between rows is continuous. Avoid picking out each
        // faraway head with a bright orange dot.
        let haze = (1.0-fr)*(1.0-fr);
        let body = vec3f(0.001,0.001,0.002)+haze*(0.042*rim_c+vec3f(0.005,0.009,0.023));
        col = mix(col, body, cov);
        col += rim_c * rim * mix(0.027, 0.17, fr);
        col += vec3<f32>(0.7, 0.8, 1.0) * ph * cov * 0.35;
    }
    return col;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let p = centred(in.uv);
    let sway = sin(u.clock4.x * 0.0625 * PI) * 0.09;
    let ro = vec3f(sway * 4.0, 3.5 + 0.18 * sin(u.flow * 0.037), 1.5);
    let rd = cam_ray(p, ro, vec3f(sway * 2.0, 8.3, STAGE_Z), 0.0, 2.06);

    // --- Opaque stage elements -------------------------------------------------
    var col = sky(rd);
    var t_hit = 1e4;
    // LED wall plane at the back of the stage.
    let tw = (STAGE_Z + 2.0 - ro.z) / rd.z;
    let wp = ro + rd * tw;
    if abs(wp.x) < 13.0 && wp.y > 2.0 && wp.y < 15.0 {
        t_hit = tw;
        let q = wp.xy;
        let cell = fract(q * 6.0);
        let px = 1.0 - smoothstep(0.4, 0.5, max(abs(cell.x - 0.5), abs(cell.y - 0.5)));
        col = wall_video(q) * (0.78 + 0.22 * px);
    }
    // Side screens.
    for (var s = -1; s <= 1; s += 2) {
        let cx = f32(s) * 21.0;
        if abs(wp.x - cx) < 4.0 && wp.y > 5.0 && wp.y < 11.0 && tw < t_hit + 1.0 {
            t_hit = tw;
            col = wall_video_n(vec2<f32>((wp.x - cx) / 3.0, (wp.y - 8.0) / 3.0) * vec2<f32>(1.4, 1.0), 1) * 0.32;
        }
    }
    // Stage deck.
    let td = box_t(ro, rd, vec3<f32>(0.0, 1.0, STAGE_Z), vec3<f32>(18.0, 1.0, 4.0));
    if td > 0.0 && td < t_hit {
        t_hit = td;
        // Spill from the lower edge of the wall outlines the front rows.
        // Let it die away at the wings and down the face of the deck.
        let lip = ro + td*rd;
        let fringe = 1.0-smoothstep(11.0,18.0,abs(lip.x));
        let spill = mix(palette(0.47+0.018*lip.x),vec3f(0.16,0.34,0.85),0.46);
        col = vec3f(0.006,0.007,0.013)+spill*fringe*exp(-1.05*max(0.0,2.0-lip.y))*0.19;
    }
    // Roof truss + two towers (dark, rim-lit by the wall).
    let truss = array<vec4<f32>, 3>(
        vec4<f32>(0.0, ROOF_Y, 15.5, 0.5),
        vec4<f32>(-15.5, ROOF_Y * 0.5, 0.5, ROOF_Y * 0.5),
        vec4<f32>(15.5, ROOF_Y * 0.5, 0.5, ROOF_Y * 0.5),
    );
    for (var k = 0; k < 3; k++) {
        let b = truss[k];
        let tt = box_t(ro, rd, vec3<f32>(b.x, b.y, STAGE_Z - 1.0), vec3<f32>(b.z, b.w, 0.5));
        if tt > 0.0 && tt < t_hit {
            t_hit = tt;
            // Lattice look: dark with a grid of catch-lights.
            let hp = ro + rd * tt;
            let g = abs(fract(hp.xy * 1.2) - 0.5);
            let lat = smoothstep(0.42, 0.5, max(g.x, g.y));
            col = vec3<f32>(0.006) + lat * palette(0.5) * 0.06 * (0.5 + u.intensity);
        }
    }

    // --- Flame jets on the stage lip (big moments) ----------------------------
    let drop = max(rx_impact(), smoothstep(0.70,0.95,u.intensity)*0.6);
    if drop > 0.0 {
        for (var j = 0; j < 6; j++) {
            let fx = (f32(j) - 2.5) * 6.0;
            let base = vec3<f32>(fx, 2.0, STAGE_Z - 3.5);
            // Project the jet's axis: distance from ray to the vertical line.
            let w = base - ro;
            let tc = dot(w.xz, rd.xz) / dot(rd.xz, rd.xz);
            let yc = ro.y + rd.y * tc - base.y;
            let dx = length((ro + rd * tc).xz - base.xz);
            let env = drop*(0.3+0.7*smoothstep(0.0,0.3,rx_kick()));
            let hgt = (0.8+5.2*rx_kick())*drop;
            if yc > 0.0 && yc < hgt + 1.5 && tc > 0.0 && tc < t_hit {
                let n = tnoise(vec3<f32>(dx * 0.3 + f32(j), yc * 0.12 - u.time * 1.4, u.time * 0.2)).r;
                let width = (0.6 + yc * 0.12) * (0.7 + n);
                let core = (1.0-smoothstep(0.0,width,dx)) * (1.0-smoothstep(hgt*0.4,hgt+1.5,yc));
                let temp = core * (1.3 - yc / (hgt + 1.5));
                col += mix(vec3<f32>(1.0, 0.25, 0.02), vec3<f32>(1.0, 0.8, 0.4), clamp(temp, 0.0, 1.0)) * core * 3.0 * env;
            }
        }
    }

    // --- Beams in the haze -------------------------------------------------------
    let drift = vec3<f32>(u.time * 0.015, 0.0, u.time * -0.01);
    for (var i = 0; i < N_BEAMS; i++) {
        let bp = beam_pos(i);
        let bd = beam_dir(i);
        let w0 = ro - bp;
        let b = dot(rd, bd);
        let dd = dot(rd, w0);
        let e = dot(bd, w0);
        let den = max(1.0 - b * b, 1e-4);
        let tc = (b * e - dd) / den;
        let sc = max((e - b * dd) / den, 0.0);
        let dist = length(ro + rd * tc - (bp + bd * sc));
        let rr = 0.05 + sc * 0.02;
        let vis = smoothstep(4.0, 9.0, tc) * smoothstep(0.0, 1.0, t_hit - tc);
        let haze = 0.3 + 1.3 * tnoise((bp + bd * sc) * 0.05 + drift).r;
        let lat = exp(-dist * dist / (rr * rr)) / (1.7725 * rr * max(sqrt(den), 0.12));
        let along = exp(-sc * 0.02) * smoothstep(0.0, 0.5, sc);
        col += beam_col(i) * beam_power(i) * lat * haze * along * vis * 0.092;
        // Lens hot-spot.
        let lv = bp - ro;
        let lt = dot(lv, rd);
        let ld = length(lv - rd * lt);
        col += beam_col(i) * beam_power(i) * (1.0-smoothstep(0.0,0.14,ld)) * 1.2 * step(0.0, lt);
    }
    // Haze glow from the LED wall into the air above the crowd.
    let glow_p = p - vec2<f32>(0.0, -0.05);
    col += wall_video(vec2<f32>(0.0, 8.5)) * 0.02 * exp(-dot(glow_p, glow_p) * 1.5);

    // --- Crowd -------------------------------------------------------------------
    let rim_c = mix(palette(0.46+0.12*p.x),vec3f(0.52,0.65,1.0),0.36)*(0.73+0.22*rx_mids());
    col = crowd(p, sway, col, rim_c);

    col += (bluen(in.pos.xy) - 0.5) * 0.003;
    return vec4<f32>(col, 1.0);
}
