// Lens light (render.rs `lens_pass`, gfx::Bloom::lens): everything present
// adds from the frame's own highlights, worked out once at half resolution
// after the bloom chain and read back by present in one tap (bloom_tex).
// Bound for this pass: bloom_tex = the bloom chain's sum (6 levels).
//
//   rgb = the scene's bloom, pre-weighted (present mixes col * (1 - w) + this)
//       + the Anamorphic effect's streaks (u.fx 9)
//       + glare: a star filter and glow off the lights (u.lens4.x)
//       + flare: ghosts and a halo mirrored through the lens centre (u.lens4.y)
//       + rays: light shafts streaming from a drifting source (u.lens4.z)
//       + halation: the red-orange bleed round highlights on film (u.post4.x)
//
// Every light here is keyed to the frame's own average, so a bright
// full-frame scene doesn't white out and a dark one with a few lamps still
// flares. The music changes their shape, never their brightness (AGENTS §2):
// streaks lengthen with the bass presence and the kick swell, the star and
// the ray source turn and swing over phrases on the smooth clock, the flare
// halo swells on the kick.

fn bl(uv: vec2<f32>) -> vec3<f32> {
    return finite(textureSampleLevel(bloom_tex, samp, uv, 0.0).rgb) / 6.0;
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// The light above the key, keeping its colour; nothing off-frame (the
// sampler mirrors, which would invent lights at the edges).
fn hot(uv: vec2<f32>, key: f32) -> vec3<f32> {
    let inb = step(0.0, uv.x) * step(uv.x, 1.0) * step(0.0, uv.y) * step(uv.y, 1.0);
    let c = bl(uv);
    let l = luma(c);
    return c * (max(l - key, 0.0) / max(l, 1e-4)) * inb;
}

// A soft cap: a light glows, it never fills the frame.
fn soft(c: vec3<f32>, cap: f32) -> vec3<f32> {
    return c / (1.0 + luma(c) / cap);
}

// Hue ramp for the chromatic fringes along streaks and ghosts.
fn spectral(t: f32) -> vec3<f32> {
    return clamp(abs(fract(t + vec3<f32>(0.0, 0.667, 0.333)) * 6.0 - 3.0) - 1.0, vec3<f32>(0.0), vec3<f32>(1.0));
}

// The frame's average and its bright level (a power mean, p = 4: near the
// brightest of the points but steadier than a max as lights move), from a
// fixed 5x5 grid (the same for every pixel, so it stays in cache).
fn frame_stats() -> vec2<f32> {
    var avg = 0.0;
    var p4 = 0.0;
    for (var gy = 0; gy < 5; gy++) {
        for (var gx = 0; gx < 5; gx++) {
            let l = luma(bl((vec2<f32>(f32(gx), f32(gy)) + 0.5) / 5.0));
            avg += l;
            p4 += l * l * l * l;
        }
    }
    return vec2<f32>(avg / 25.0, sqrt(sqrt(p4 / 25.0)));
}

// Anamorphic (u.fx 9): long horizontal streaks, tinted cool; their length
// breathes with the bass presence.
fn anamorphic(uv: vec2<f32>, avg: f32, j: f32) -> vec3<f32> {
    let key = 0.02 + 1.6 * avg;
    let len = 0.55 + 0.3 * u.pres4.x;
    var s = 0.0;
    for (var i = 0; i < 8; i++) {
        let t = (f32(i) + j) / 8.0;
        let o = t * len;
        let w = exp(-2.5 * t);
        s += (max(luma(bl(uv + vec2<f32>(o, 0.0))) - key, 0.0) + max(luma(bl(uv - vec2<f32>(o, 0.0))) - key, 0.0)) * w;
    }
    s = s / 8.0 * 12.0;
    return vec3<f32>(0.3, 0.55, 1.0) * (s / (1.0 + s)) * 0.6;
}

// Glare: a six-point star filter plus a tight glow on every light. The star
// turns slowly, swinging one way then the other over 16 bars; its points
// reach further with the bass presence and stretch on each kick. A faint
// spectral fringe runs out along each point, as through real star glass.
fn glare(uv: vec2<f32>, key: f32, j: f32) -> vec3<f32> {
    let asp = aspect();
    let ang0 = 0.3 + 0.35 * sin(TAU * u.flow / 64.0);
    let len = 0.09 + 0.09 * u.pres4.x + 0.07 * kick_swell();
    var acc = vec3<f32>(0.0);
    for (var k = 0; k < 3; k++) {
        let a = ang0 + f32(k) * PI / 3.0;
        let dir = vec2<f32>(cos(a) / asp, sin(a)) * len;
        for (var i = 0; i < 8; i++) {
            let t = (f32(i) + j) / 8.0;
            let w = exp(-3.5 * t) * (1.0 - t);
            let tint = mix(vec3<f32>(1.0), spectral(0.15 + t * 0.7), 0.35 * t);
            acc += (hot(uv + dir * t, key * 1.6) + hot(uv - dir * t, key * 1.6)) * (w * tint);
        }
    }
    let star = acc / 8.0 * 3.0;
    let glow = hot(uv, key) * 0.3;
    return soft(star + glow, 1.2);
}

// Flare: ghosts of the lights mirrored through the lens centre, each a
// different coating tint with a little colour split, and a halo ring. The
// ghosts spread with the bass presence; the halo swells on the kick.
fn flare(uv: vec2<f32>, key_in: f32) -> vec3<f32> {
    let asp = aspect();
    // Ghosts come from the hottest lights only: a big lit screen ghosting
    // whole read as a coloured fog over the frame.
    let key = key_in * 2.5 + 0.08;
    let g = vec2<f32>(1.0) - uv;
    let toc = vec2<f32>(0.5) - g;
    let spacing = 0.34 + 0.12 * u.pres4.x;
    var acc = vec3<f32>(0.0);
    for (var i = 1; i < 6; i++) {
        let p = g + toc * spacing * f32(i) * 1.3 - toc * 0.5;
        let fall = 1.0 - smoothstep(0.0, 0.75, length((p - 0.5) * vec2<f32>(asp, 1.0)));
        let split = toc * 0.012 * f32(i);
        let c = vec3<f32>(
            hot(p + split, key).r,
            hot(p, key).g,
            hot(p - split, key).b
        );
        let tint = 0.55 + 0.45 * cos(TAU * (f32(i) * 0.27 + vec3<f32>(0.0, 0.33, 0.67)));
        acc += c * tint * fall * fall * (0.9 / f32(i) + 0.15);
    }
    // The halo: a ring round the centre, the lights seen at a fixed radius.
    let dn = toc * vec2<f32>(asp, 1.0);
    let hv = normalize(dn + vec2<f32>(1e-5, 0.0)) / vec2<f32>(asp, 1.0) * (0.3 + 0.06 * kick_swell());
    let hp = g + hv;
    let ring = pow(clamp(1.0 - length((hp - 0.5) * vec2<f32>(asp, 1.0)) / 0.75, 0.0, 1.0), 4.0);
    let halo = vec3<f32>(hot(hp + hv * 0.03, key).r, hot(hp, key).g, hot(hp - hv * 0.03, key).b) * ring;
    return soft(acc * 0.3 + halo * 0.18, 0.5);
}

// Rays: light streaming out of the lights, away from a source that drifts
// across the upper frame over 16 bars (a sun behind the scene). The shafts'
// reach swings with the phrase and grows with the bass presence.
fn rays(uv: vec2<f32>, key: f32, j: f32) -> vec3<f32> {
    let src = vec2<f32>(0.5 + 0.2 * sin(TAU * u.flow / 64.0), 0.4 + 0.1 * sin(TAU * u.flow / 48.0 + 1.0));
    let reach = 0.45 + 0.15 * sin(TAU * u.flow / 32.0) + 0.2 * u.pres4.x;
    let d = (src - uv) * reach;
    var acc = vec3<f32>(0.0);
    for (var i = 0; i < 16; i++) {
        let t = (f32(i) + j) / 16.0;
        acc += hot(uv + d * t, key * 1.2) * (1.0 - t);
    }
    return soft(acc / 16.0 * 1.4, 0.6);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let st = frame_stats();
    let avg = st.x;
    // Keyed above the frame's average, so a dark scene's few lamps flare
    // and its walls don't; but never above most of its bright level, or an
    // evenly lit frame (plasma, camera footage) had no light over the key
    // and glare, flare and rays did nothing on it.
    let key = min(0.03 + 1.4 * avg, 0.75 * st.y);
    let j = bluen(in.pos.xy);
    var c = vec3<f32>(0.0);
    if u.bloom > 0.0 {
        c += bl(uv) * clamp(u.bloom, 0.0, 1.0) * 0.12;
    }
    if abs(u.fx - 9.0) < 0.5 {
        c += anamorphic(uv, avg, j) * clamp(u.fx_amt, 0.0, 1.0);
    }
    let gl = clamp(u.lens4.x, 0.0, 1.0);
    if gl > 0.0 {
        c += glare(uv, key, j) * gl;
    }
    let fl = clamp(u.lens4.y, 0.0, 1.0);
    if fl > 0.0 {
        c += flare(uv, key) * fl;
    }
    let ry = clamp(u.lens4.z, 0.0, 1.0);
    if ry > 0.0 {
        c += rays(uv, key, fract(j + 0.37)) * ry;
    }
    let fm = clamp(u.post4.x, 0.0, 1.0);
    if fm > 0.0 {
        // Halation: highlights bleed red-orange into what's round them.
        c += soft(hot(uv, key * 0.5), 0.8) * vec3<f32>(1.0, 0.3, 0.1) * 0.35 * fm;
    }
    return vec4<f32>(c, 1.0);
}
