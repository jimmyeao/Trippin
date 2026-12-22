// Text overlays — rasterised glyph masks composited over the finished
// frame in the present pass, so post FX (mirror/flip/kaleido) never garble
// the lettering. One mask texture per text slot (the editor's two text
// lanes); colour and motion are procedural per style. Must match
// `TextSlotU`/`TextUniforms` in src/text.rs.

struct TS {
    quad: vec4<f32>,   // centre xy + half-size wh, centred coords
    aspect: f32,       // mask width / height; <0.01 = empty slot
    style: f32,        // 0 neon · 1 fire · 2 wave · 3 glitch · 4 pulse · 5 chrome
    opacity: f32,      // fade envelope from the render loop
    born: f32,         // u.time when the block started
    life: f32,         // block length in seconds (0 = untimed)
    hue: f32,          // colour seed
    anim: f32,         // 0 fade · 1 rise · 2 drop · 3 slide · 4 zoom · 5 type
    fx: f32,           // 0 none · 1 punch · 2 shake · 3 strobe · 4 bounce · 5 shatter
};

struct T {
    slots: array<TS, 2>,
};

@group(1) @binding(0) var mask0: texture_2d<f32>;
@group(1) @binding(1) var mask1: texture_2d<f32>;
@group(1) @binding(2) var<uniform> t: T;

// The masks are signed distance fields (`text::rasterize_sdf`): 0.5 on the
// glyph edge, +-0.5 at SPREAD mask pixels inside / outside. Must match
// `text::SDF_SPREAD`.
const SPREAD: f32 = 28.0;

fn mask_at(slot: i32, luv: vec2<f32>) -> f32 {
    if slot == 1 {
        return textureSampleLevel(mask1, samp, luv, 0.0).r;
    }
    return textureSampleLevel(mask0, samp, luv, 0.0).r;
}

fn mask_dim(slot: i32) -> vec2<f32> {
    if slot == 1 {
        return vec2<f32>(textureDimensions(mask1));
    }
    return vec2<f32>(textureDimensions(mask0));
}

// Signed distance to the glyph edge in mask pixels (+ inside).
fn dist(slot: i32, luv: vec2<f32>) -> f32 {
    let inside = all(luv >= vec2<f32>(0.0)) && all(luv <= vec2<f32>(1.0));
    return select(-SPREAD, (mask_at(slot, luv) - 0.5) * 2.0 * SPREAD, inside);
}

// Every style is drawn from the field: an antialiased fill sized to the
// pixels on screen, a rim along the outline, a halo outside, and a soft
// dark shadow behind so the words read on bright scenes too.
fn shade(slot: i32, p: vec2<f32>) -> vec4<f32> {
    let s = t.slots[slot];
    if s.opacity < 0.005 || s.aspect < 0.01 {
        return vec4<f32>(0.0);
    }
    var luv = (p - s.quad.xy) / s.quad.zw * 0.5 + 0.5;
    let lt = u.time - s.born;
    let style = i32(s.style + 0.5);
    let anim = i32(s.anim + 0.5);

    // Entrance animation (video-editor style): warps the sampled mask during
    // the first ~0.7 s. luv is mask-space, so +y shifts the glyph UP-screen.
    var zoom = 1.0;
    if anim >= 1 && anim <= 4 {
        let e = 1.0 - pow(1.0 - clamp(lt / 0.7, 0.0, 1.0), 3.0);
        if anim == 1 { // rise: slides up into place
            luv.y -= (1.0 - e) * 0.55;
        } else if anim == 2 { // drop: falls from above
            luv.y += (1.0 - e) * 0.55;
        } else if anim == 3 { // slide: in from the left
            luv.x += (1.0 - e) * 0.7;
        } else { // zoom: pops from small to full
            zoom = 0.3 + 0.7 * e;
            luv = (luv - 0.5) / zoom + 0.5;
        }
    }

    // Beat-driven effects (TextFx) — uv warps here, strobe on the alpha below.
    let fx = i32(s.fx + 0.5);
    if fx == 1 { // punch: pops bigger on every beat
        let sc = 1.0 + 0.22 * beat_pulse(9.0);
        zoom *= sc;
        luv = (luv - 0.5) / sc + 0.5;
    } else if fx == 2 { // shake: jolts on the kicks
        let k = floor(u.time * 30.0);
        let j = vec2<f32>(hash21(vec2(k, s.hue)), hash21(vec2(k + 7.3, s.hue))) - 0.5;
        luv += j * (0.006 + 0.05 * u.kick);
    } else if fx == 4 { // bounce: a wave runs through the letters each beat
        luv.y += sin(luv.x * 11.0 - u.beat * 6.2831853) * (0.025 + 0.06 * beat_pulse(5.0));
    } else if fx == 5 { // shatter: blocks jump apart on the kicks
        let cell = floor(luv * vec2<f32>(14.0, 4.0));
        let k = floor(u.beat * 2.0);
        let d = vec2<f32>(hash21(cell + k), hash21(cell.yx + k * 1.7)) - 0.5;
        luv += d * (0.02 + 0.16 * u.kick);
    }

    // uv warps first — they move the whole glyph, not the shading.
    if style == 2 {
        // Wave: the line rides a sine that also bobs on the beat.
        luv.y += sin(luv.x * 7.0 + lt * 2.6) * 0.045
               + sin(luv.x * 3.0 - lt * 1.1) * 0.02 * (0.5 + u.kick);
    }
    if style == 3 {
        // Glitch: horizontal slices jump sideways in bursts.
        let row = floor(luv.y * 22.0);
        let tick = floor(lt * 13.0);
        let gate = step(0.72, hash21(vec2(row * 3.1, tick * 0.37)));
        // Keep the tear within a fraction of a letter on long lyric lines.
        luv.x += (hash21(vec2(row, tick)) - 0.5) * min(0.14, 48.0 / mask_dim(slot).x) * gate;
    }
    if style == 4 {
        // Pulse: the whole quad breathes with the beat.
        let sc = 1.0 + 0.14 * beat_pulse(7.0);
        zoom *= sc;
        luv = (luv - 0.5) / sc + 0.5;
    }

    // Mask pixels per screen pixel: the edge is antialiased over about one
    // screen pixel whatever size the words are drawn at.
    let px = mask_dim(slot).y / max(s.quad.w * u.res_y * zoom, 1.0);
    let aa = max(px * 0.7, 0.05);
    let d = dist(slot, luv);
    let m = smoothstep(-aa, aa, d);
    // Rim: a band along the outline, ~3 mask px (a 160 px cap) or a pixel.
    let rw = max(3.0, px * 1.2);
    let rim = exp(-(d * d) / (rw * rw));
    // Halo: fades out over the spread beyond the edge.
    let halo = exp(min(d, 0.0) * 4.5 / SPREAD) * (1.0 - m);
    // Shadow: a soft dark pad round the letters, a little below them.
    let ds = dist(slot, luv + vec2<f32>(0.0, -0.035));
    let shadow = smoothstep(-SPREAD * 0.85, aa, ds) * 0.55;

    var col = vec3<f32>(0.0);
    var a = m;
    if style == 0 {
        // Neon: a white-hot fill, a saturated tube along the outline and a
        // glow that swells on the kicks; faint mains flicker.
        let flick = 0.92 + 0.08 * hash21(vec2(floor(lt * 24.0), s.hue));
        let pc = palette(0.6 + s.hue + lt * 0.05);
        let tint = pc * pc * 1.6 + 0.05;
        let glow = halo * (0.55 + 1.1 * u.kick);
        col = mix(tint, vec3<f32>(1.0), 0.78) * 1.25 * m
            + tint * rim * 1.6
            + tint * glow;
        col *= flick;
        a = max(max(m, rim * 0.9), glow * 0.45);
    } else if style == 1 {
        // Fire: flame gradient scrolls up inside the letters.
        let n = noise(vec2(luv.x * 6.0, luv.y * 3.5 - lt * 2.4));
        let h = clamp(luv.y + n * 0.5, 0.0, 1.0);
        col = mix(vec3<f32>(1.6, 0.9, 0.1), vec3<f32>(1.2, 0.15, 0.02), h) * m;
        col += vec3<f32>(1.4, 0.5, 0.05) * (rim * 0.7 + halo * 0.5 * (0.6 + u.kick));
        a = max(max(m, rim * 0.6), halo * 0.35);
    } else if style == 2 {
        // Wave: palette scrolls left-to-right through the letters.
        col = palette(luv.x * 0.6 + lt * 0.22 + s.hue) * m * 1.5;
        let pc = palette(lt * 0.22 + s.hue + 0.4);
        col += pc * (rim * 1.1 + halo * 0.6);
        a = max(max(m, rim * 0.6), halo * 0.35);
    } else if style == 3 {
        // Glitch: RGB split + burst inversion.
        let off = (0.012 + 0.01 * u.kick) * min(1.0, 340.0 / mask_dim(slot).x);
        let mr = smoothstep(-aa, aa, dist(slot, luv + vec2<f32>(off, 0.0)));
        let mb = smoothstep(-aa, aa, dist(slot, luv - vec2<f32>(off, 0.0)));
        col = vec3<f32>(mr * 1.5, m * 0.9, mb * 1.5);
        let invert = step(0.93, hash21(vec2(floor(lt * 9.0), 7.0 + s.hue)));
        col = mix(col, vec3<f32>(1.0) - col, invert);
        a = max(m, max(mr, mb));
    } else if style == 4 {
        // Pulse: white-hot core that slams on each beat.
        let pump = beat_pulse(7.0);
        col = mix(palette(s.hue + luv.y * 0.25), vec3<f32>(2.2), pump * 0.8) * m;
        col += palette(s.hue + 0.5) * (rim + halo * 0.6) * (0.8 + 2.0 * u.kick);
        a = max(max(m, rim * 0.6), halo * 0.4);
    } else {
        // Chrome: brushed metal bands with a beat-brightened sheen, and a
        // bevel: lit along the top of each stroke, dark along the bottom.
        let band = sin(luv.y * 16.0 + lt * 0.7) * 0.5 + 0.5;
        let sheen = smoothstep(0.2, 0.8, fract(luv.x - lt * 0.11));
        let metal = mix(vec3<f32>(0.42), vec3<f32>(0.95, 1.0, 1.1), band * sheen);
        let up = dist(slot, luv + vec2<f32>(0.0, 2.0 / mask_dim(slot).y)) - d;
        let bevel = clamp(1.0 - up * 0.6, 0.4, 1.6) * smoothstep(SPREAD * 0.35, 0.0, d);
        col = metal * m * (0.8 + 0.6 * u.energy) * mix(1.0, bevel, 0.6);
        col += vec3<f32>(0.9, 0.95, 1.0) * (rim * 0.8 + halo * 0.25);
        a = max(m, rim * 0.6);
    }

    // Typewriter: left-to-right reveal with a blinking caret. Runs on the
    // final colour/alpha so it composes with every style above.
    if anim == 5 {
        let rev = clamp(lt / 1.2, 0.0, 1.0);
        let vis = 1.0 - smoothstep(rev - 0.02, rev + 0.02, luv.x);
        let caret = (1.0 - smoothstep(0.0, 0.012, abs(luv.x - rev)))
                  * step(rev, 0.995)
                  * step(0.15, luv.y) * step(luv.y, 0.85)
                  * step(0.5, fract(lt * 1.6));
        col = col * vis + palette(s.hue + 0.5) * caret * 1.6;
        a = max(a * vis, caret * 0.9);
    }

    if fx == 3 { // strobe: on/off on the eighth notes
        let on = step(0.5, fract(u.beat * 2.0 + 0.25));
        col *= on;
        a *= on;
    }

    // Under it all, the shadow (black, so only its alpha).
    a = a + shadow * (1.0 - a);
    a *= s.opacity * u.master;
    return vec4<f32>(col * s.opacity * u.master, a);
}

fn over(front: vec4<f32>, back: vec4<f32>) -> vec4<f32> {
    return front + back * (1.0 - front.a);
}

// A soft dark band behind words on screen (a broadcast lower third): the
// scene carries on, a little dimmer where the words are, so they read.
fn veil(slot: i32, p: vec2<f32>) -> f32 {
    let s = t.slots[slot];
    if s.opacity < 0.005 || s.aspect < 0.01 {
        return 0.0;
    }
    let dy = (p.y - s.quad.y) / max(s.quad.w * 1.3, 0.05);
    let dx = max(abs(p.x - s.quad.x) - s.quad.z, 0.0) / 0.45;
    return 0.34 * s.opacity * u.master * exp(-dy * dy) * exp(-dx * dx);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let p = centred(in.uv);
    var out = shade(1, p);
    out = over(shade(0, p), out);
    let v = max(veil(0, p), veil(1, p));
    return over(out, vec4<f32>(0.0, 0.0, 0.0, v));
}

// Private HDR glass and bloom. Keep the hue around the white centre even
// on bright footage by absorbing the scene locally under the halo.
@fragment
fn fs_neon(in: VsOut) -> @location(0) vec4<f32> {
    let tube = textureSampleLevel(mask0, samp, in.uv, 0.0);
    let glow = textureSampleLevel(mask1, samp, in.uv, 0.0).rgb;
    let light = tube.rgb + 0.245 * glow + vec3<f32>(1.7 * (1.0 - tube.a));
    let rgb = clamp((light * (2.51 * light + 0.03)) / (light * (2.43 * light + 0.59) + 0.14),
                    vec3<f32>(0.0), vec3<f32>(1.0));
    let halo = max(glow.r, max(glow.g, glow.b));
    // Keep bright bars and trim behind the tubes. Only attenuate the
    // destination, so the light profile over black stays unchanged.
    let shade = 0.95 * (1.0 - exp(-3.65 * halo));
    let coverage = max(rgb.r, max(rgb.g, rgb.b));
    return vec4<f32>(rgb, mix(coverage, 1.0, shade)) * u.master;
}
