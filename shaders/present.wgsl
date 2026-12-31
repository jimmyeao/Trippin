// Post-process the scene's HDR frame onto the window: FX transform (mirror /
// kaleido, per u.fx/u.fx_amt), kick-driven chromatic aberration or the
// spectral dispersion, the lens pass's light (bloom for scenes that opt in
// with `// @bloom`, glare, flare, rays, halation: lens.wgsl), tone mapping
// (ACES, or AgX for `// @tonemap agx`), the film print and light leaks,
// vignette, cut flash and film grain.

fn aces(x: vec3<f32>) -> vec3<f32> {
    return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), vec3<f32>(0.0), vec3<f32>(1.0));
}

// u.fx modes: 1 mirror X, 2 mirror Y, 3 quad mirror, 4 kaleido 6, 5 kaleido 8,
// then the lens effects: 6 glass ribs, 7 glass fan, 8 fly eye, 9 anamorphic,
// 10 melt, 11 pixels, 12 tiles, 13 twist (`Fx` in config.rs).
// The fold axis is the screen centre, so a centred subject (the dancer) stays
// whole and symmetric rather than being split out to the screen edges.
// Returns the uv to read the scene at, and z: a light factor for the lens
// effects' own highlights (glass edges, facet rims; 0 = none).
// The lens effects move like the scenes do (AGENTS §2): their shape follows
// the slow presence and the smooth clocks, swinging over phrases; nothing
// pulses on the beat.
fn fx_uv(uv: vec2<f32>, m: i32) -> vec3<f32> {
    if m == 1 {
        return vec3<f32>(0.5 - abs(uv.x - 0.5), uv.y, 0.0);
    }
    if m == 2 {
        return vec3<f32>(uv.x, 0.5 - abs(uv.y - 0.5), 0.0);
    }
    if m == 3 {
        return vec3<f32>(0.5 - abs(uv - 0.5), 0.0);
    }
    let asp = aspect();
    let d = (uv - 0.5) * vec2<f32>(asp, 1.0);
    let swing = sin(TAU * u.flow / 32.0);
    if m == 4 || m == 5 {
        let seg = select(8.0, 6.0, m == 4);
        let r = length(d);
        let w = TAU / seg;
        let a = abs(fract(angle(d) / w) * w - w * 0.5);
        return vec3<f32>(0.5 + vec2<f32>(cos(a), sin(a)) * r / vec2<f32>(asp, 1.0), 0.0);
    }
    if m == 6 {
        // Glass ribs: fluted glass, each rib a lens that shifts its slice of
        // the frame; the ribs lean with the phrase and refract harder with
        // the bass presence.
        let n = 16.0;
        let q = rot(0.18 * swing) * d;
        let f = fract(q.x * n / asp + 0.5) - 0.5;
        let k = (0.05 + 0.07 * u.pres4.x) * asp / n * 6.0;
        let off = rot(-0.18 * swing) * vec2<f32>(f * k, 0.0);
        let lite = 0.35 * smoothstep(0.32, 0.5, abs(f)) - 0.12 * (1.0 - abs(f) * 2.0);
        return vec3<f32>(uv - off / vec2<f32>(asp, 1.0), lite);
    }
    if m == 7 {
        // Glass fan: the same glass bent round the centre in wedges, the fan
        // turning slowly on the energy clock.
        let n = 18.0;
        let r = length(d);
        let a = angle(d) + u.clock4.x * 0.02;
        let f = fract(a * n / TAU + 0.5) - 0.5;
        let k = (0.25 + 0.35 * u.pres4.x) / n * TAU;
        let a2 = angle(d) - f * k;
        let q = vec2<f32>(cos(a2), sin(a2)) * r;
        let lite = 0.35 * smoothstep(0.32, 0.5, abs(f)) * smoothstep(0.02, 0.15, r);
        return vec3<f32>(0.5 + q / vec2<f32>(asp, 1.0), lite);
    }
    if m == 8 {
        // Fly eye: a honeycomb of lenses, each showing its own patch of the
        // frame magnified and turned over; the lenses grow with the bass
        // presence and the comb drifts on the energy clock.
        let size = 0.09 + 0.04 * u.pres4.x;
        let p = d / size + vec2<f32>(u.clock4.x * 0.03, 0.0);
        let s = vec2<f32>(1.0, 1.7320508);
        let a = p - s * floor(p / s + 0.5);
        let b = (p - s * 0.5) - s * floor((p - s * 0.5) / s + 0.5);
        let g = select(b, a, dot(a, a) < dot(b, b));
        let c = (p - g - vec2<f32>(u.clock4.x * 0.03, 0.0)) * size;
        let q = c - g * size * 0.9;
        let rim = smoothstep(0.38, 0.5, length(g));
        return vec3<f32>(0.5 + q / vec2<f32>(asp, 1.0), 0.35 * rim - 0.15 * rim * rim);
    }
    if m == 10 {
        // Melt: the frame drips down in runs whose length follows the bass
        // presence; the runs crawl on the energy clock.
        let x = uv.x * 9.0;
        let n = noise(vec2<f32>(x, u.clock4.x * 0.05)) * 0.7 + noise(vec2<f32>(x * 3.1, u.clock4.x * 0.08 + 4.0)) * 0.3;
        let run = smoothstep(0.3, 0.8, n);
        let depth = (0.12 + 0.22 * u.pres4.x) * run * (0.15 + 0.85 * uv.y);
        return vec3<f32>(uv.x, uv.y - depth, 0.0);
    }
    if m == 11 {
        // Pixels: big pixels whose size breathes with the bass presence.
        let px = (8.0 + 18.0 * u.pres4.x) / u.res_y;
        let c = (floor(d / px) + 0.5) * px;
        let e = abs(fract(d / px) - 0.5);
        let gap = smoothstep(0.42, 0.5, max(e.x, e.y));
        return vec3<f32>(0.5 + c / vec2<f32>(asp, 1.0), -0.35 * gap);
    }
    if m == 12 {
        // Tiles: the frame repeated in mirrored tiles (the sampler mirrors),
        // zooming with the bass presence and drifting on the energy clock,
        // the drift swinging round over phrases.
        let n = 2.6 + 0.8 * u.pres4.x;
        let drift = vec2<f32>(cos(swing * 1.2), sin(swing * 1.2)) * u.clock4.x * 0.01;
        return vec3<f32>(0.5 + d * n / vec2<f32>(asp, 1.0) * 0.5 + drift, 0.0);
    }
    if m == 13 {
        // Twist: a whirl round the centre that winds one way, then the other,
        // over eight bars, tighter with the bass presence.
        let r = length(d);
        let k = 1.6 * swing * (0.6 + 0.6 * u.pres4.x);
        let fall = 1.0 - smoothstep(0.0, 0.9, r);
        let q = rot(k * fall * fall) * d;
        return vec3<f32>(0.5 + q / vec2<f32>(asp, 1.0), 0.0);
    }
    return vec3<f32>(uv, 0.0);
}

// The Anamorphic effect's streaks (u.fx 9), the scene's bloom and the lens
// light (glare, flare, rays, halation) are worked out at half res by
// lens.wgsl and read here in one tap of bloom_tex.

// Hue ramp for the spectral dispersion.
fn spectral(t: f32) -> vec3<f32> {
    return clamp(abs(fract(t + vec3<f32>(0.0, 0.667, 0.333)) * 6.0 - 3.0) - 1.0, vec3<f32>(0.0), vec3<f32>(1.0));
}

// Dispersion (u.lens4.w): the frame split through a prism, the spectrum
// fanned out from the centre, growing toward the edges as through a real
// lens. The fan widens with the bass presence and the kick swell (shape:
// the light spreads, it never brightens).
fn dispersed(uv: vec2<f32>, amt: f32) -> vec3<f32> {
    let d = uv - 0.5;
    let r2 = dot(d * vec2<f32>(aspect(), 1.0), d * vec2<f32>(aspect(), 1.0));
    let k = amt * (0.012 + 0.012 * u.pres4.x + 0.01 * kick_swell()) * (0.4 + 2.2 * r2);
    var acc = vec3<f32>(0.0);
    var wsum = vec3<f32>(0.0);
    for (var i = 0; i < 7; i++) {
        let t = (f32(i) + 0.5) / 7.0;
        let w = spectral(t * 0.85);
        acc += finite(textureSampleLevel(prev_tex, samp, uv - d * k * (t - 0.5) * 2.0, 0.0).rgb) * w;
        wsum += w;
    }
    return acc / max(wsum, vec3<f32>(1e-3));
}

// Glitch (u.post4.z): slices of the frame torn sideways with a colour split,
// re-cut 15 times a second while it lasts. It strikes on the last beat of
// about half the bars and on big mid-high hits (fills), and stays away in
// breakdowns. It moves the picture; it never flashes it.
// Returns (x offset, colour split).
fn glitch(uv: vec2<f32>, amt: f32) -> vec2<f32> {
    let bar = floor(u.beat / 4.0);
    let tail = smoothstep(0.86, 0.89, u.bar_phase) * step(0.5, hash21(vec2<f32>(bar, 3.7)));
    let fill = smoothstep(0.6, 0.95, u.hits4.z) * 0.7;
    let e = max(tail, fill) * (1.0 - u.calm) * amt;
    if e < 0.01 {
        return vec2<f32>(0.0);
    }
    let tick = floor(u.time * 15.0);
    let rows = 10.0 + floor(24.0 * hash21(vec2<f32>(tick, 1.3)));
    let row = floor(uv.y * rows);
    let h = hash21(vec2<f32>(row, tick));
    let on = step(1.0 - 0.5 * e, h);
    let shift = (hash21(vec2<f32>(row + 17.0, tick)) - 0.5) * 0.18 * e * on;
    return vec2<f32>(shift, abs(shift) * 0.5 + 0.003 * e);
}

// Film (u.post4.x), in display space: a print curve (deeper toe, a
// shoulder that rolls the highlights warm, shadows a touch cool).
fn film_print(c: vec3<f32>) -> vec3<f32> {
    let l = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    var v = c * c * (3.0 - 2.0 * c);
    v = mix(c, v, 0.55);
    let warm = vec3<f32>(1.03, 1.0, 0.95);
    let cool = vec3<f32>(0.97, 1.0, 1.04);
    return v * mix(cool, warm, smoothstep(0.15, 0.7, l));
}

// Light leaks (u.post4.y): warm light spilling in from the frame's edges, as
// when film is fogged in the camera. Two leaks slide round the frame on 8-
// and 12-bar cycles, their edges warped by slow noise, spreading wider with
// the bass presence. They breathe over phrases, never on the beat.
fn leaks(uv: vec2<f32>) -> vec3<f32> {
    let asp = aspect();
    var acc = vec3<f32>(0.0);
    for (var k = 0; k < 2; k++) {
        let fk = f32(k);
        let ph = u.flow / (32.0 + 16.0 * fk) + fk * 0.43;
        let a = TAU * ph;
        // The leak's centre runs round just outside the frame.
        let c = vec2<f32>(0.5 + 0.62 * cos(a), 0.5 + 0.6 * sin(a * (1.0 + 0.3 * fk)));
        let w = vec2<f32>(
            noise(uv * 2.2 + vec2<f32>(u.flow * 0.02, fk * 7.0)),
            noise(uv * 2.2 + vec2<f32>(fk * 3.0, u.flow * 0.017))
        ) - 0.5;
        let d = (uv + w * 0.25 - c) * vec2<f32>(asp, 1.0);
        let spread = 0.12 + 0.08 * u.pres4.x;
        let fall = exp(-dot(d, d) / spread);
        let breathe = 0.55 + 0.45 * sin(TAU * ph * 2.0 + fk);
        let p = palette(0.1 + 0.3 * fk + 0.1 * sin(a));
        let tint = mix(select(vec3<f32>(1.0, 0.25, 0.3), vec3<f32>(1.0, 0.45, 0.12), k == 0), p * p, 0.3);
        acc += tint * fall * breathe;
    }
    return acc;
}

// AgX (Troy Sobotka; Benjamin Wrensch's polynomial fit). Holds hue and
// desaturates toward white in the highlights instead of skewing to
// neon-yellow — the realistic scenes are lit for it.
fn agx(x: vec3<f32>) -> vec3<f32> {
    let m_in = mat3x3<f32>(
        vec3<f32>(0.842479062253094, 0.0423282422610123, 0.0423756549057051),
        vec3<f32>(0.0784335999999992, 0.878468636469772, 0.0784336),
        vec3<f32>(0.0792237451477643, 0.0791661274605434, 0.879142973793104)
    );
    let m_out = mat3x3<f32>(
        vec3<f32>(1.19687900512017, -0.0528968517574562, -0.0529716355144438),
        vec3<f32>(-0.0980208811401368, 1.15190312990417, -0.0980434501171241),
        vec3<f32>(-0.0990297440797205, -0.0989611768448433, 1.15107367264116)
    );
    let min_ev = -12.47393;
    let max_ev = 4.026069;
    var v = m_in * max(x, vec3<f32>(1e-10));
    v = clamp(log2(v), vec3<f32>(min_ev), vec3<f32>(max_ev));
    v = (v - min_ev) / (max_ev - min_ev);
    let v2 = v * v;
    let v4 = v2 * v2;
    v = 15.5 * v4 * v2 - 40.14 * v4 * v + 31.96 * v4 - 6.868 * v2 * v + 0.4298 * v2 + 0.1191 * v - 0.00232;
    // "Punchy" look (power 1.35, sat 1.4): base AgX lifts the shadows a lot,
    // which reads as grey on a club screen.
    v = pow(max(v, vec3<f32>(0.0)), vec3<f32>(1.35));
    let l = dot(v, vec3<f32>(0.2126, 0.7152, 0.0722));
    v = l + 1.4 * (v - l);
    v = m_out * v;
    // The fit outputs display-encoded values; the surface is sRGB, so undo
    // the 2.2 encode and let the hardware re-apply it.
    return pow(clamp(v, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(2.2));
}

// The camera layer's key: how much of the camera shows at c (1 = all).
// Green/blue screen (chroma), dark background (luma), or none.
fn cam_key(c: vec3<f32>, person: f32) -> f32 {
    let key = i32(u.cam4.z + 0.5);
    let tol = clamp(u.cam4.w, 0.0, 1.0);
    if key == 4 {
        // The model's mask: tolerance moves the edge in or out.
        let mid = 0.65 - 0.3 * tol;
        return smoothstep(mid - 0.15, mid + 0.15, person);
    }
    if key == 1 {
        let d = c.g - max(c.r, c.b);
        return 1.0 - smoothstep(0.02 + 0.12 * tol, 0.1 + 0.2 * tol, d);
    }
    if key == 2 {
        let d = c.b - max(c.r, c.g);
        return 1.0 - smoothstep(0.02 + 0.12 * tol, 0.1 + 0.2 * tol, d);
    }
    if key == 3 {
        let l = dot(c, vec3<f32>(0.299, 0.587, 0.114));
        return smoothstep(0.02 + 0.12 * tol, 0.08 + 0.2 * tol, l);
    }
    return 1.0;
}

// Photosensitive-safe limiter state (gfx::Statics::lum): the average
// luminance the frame may show, the gain that holds it there, on, and the
// rise allowed per second.
struct Lum {
    ref_l: f32,
    gain: f32,
    on: f32,
    rate: f32,
};
@group(0) @binding(11) var<storage, read_write> lum: Lum;

fn scene_pixel(scr_uv: vec2f, fxm: i32, amt: f32, film: f32, clear_bg: bool) -> vec4f {
    let fx = fx_uv(scr_uv, fxm);
    var uv = mix(scr_uv, fx.xy, amt);
    // Film: gate weave, the frame drifting a hair in the gate (slow noise).
    if film > 0.0 {
        let wv = vec2<f32>(noise(vec2<f32>(u.time * 1.7, 3.0)), noise(vec2<f32>(5.0, u.time * 1.3))) - 0.5;
        uv += wv * vec2<f32>(0.6, 1.0) * 0.0025 * film;
    }
    let gl = glitch(uv, select(clamp(u.post4.z, 0.0, 1.0), 0.0, clear_bg));
    uv.x += gl.x;
    let dir = uv - 0.5;
    let disp = clamp(u.lens4.w, 0.0, 1.0);
    var col: vec3<f32>;
    if disp > 0.0 && gl.y == 0.0 {
        col = dispersed(uv, disp);
    } else {
        let split = vec2<f32>(gl.y, 0.0);
        let ca = select(0.004 + 0.012 * u.kick * u.intensity, 0.0, u.lens4.w < 0.0);
        col = finite(vec3<f32>(
            textureSampleLevel(prev_tex, samp, uv + dir * ca + split, 0.0).r,
            textureSampleLevel(prev_tex, samp, uv, 0.0).g,
            textureSampleLevel(prev_tex, samp, uv - dir * ca - split, 0.0).b
        ));
    }
    // The lens effects' own light (glass edges, facet rims).
    col *= max(1.0 + fx.z * amt, 0.0);
    // Transparent mode: the target holds the dancer premultiplied over
    // alpha 0 — carry its coverage through.
    let cover = textureSampleLevel(prev_tex, samp, uv, 0.0).a;
    if u.post4.w > 0.5 {
        // lens.wgsl: the bloom pre-weighted by w (so this is mix(col, b, w)),
        // plus the anamorphic streaks, glare, flare, rays and halation.
        let w = select(0.0, clamp(u.bloom, 0.0, 1.0) * 0.12, u.bloom > 0.0);
        col = col * (1.0 - w) + finite(textureSampleLevel(bloom_tex, samp, uv, 0.0).rgb);
    }
    let expo = 0.75 + 0.35 * u.intensity;
    // AgX lifts black off zero — a grey veil over the camera in transparent
    // mode — so that mode always takes ACES (black stays black).
    if u.tonemap > 0.5 && !clear_bg {
        col = agx(col * expo * 1.25);
    } else {
        col = aces(col * expo);
    }
    // The camera layer, in display space after tone mapping so the camera
    // looks like itself on every scene (ACES or AgX): behind the scene (it
    // shows through the scene's dark parts) or keyed in front of it.
    // cam4.x: the mode (1 behind, 2 in front), plus 4 for the rotoscope look.
    let cm_all = i32(u.cam4.x + 0.5);
    let cmode = cm_all % 4;
    if cmode > 0 && !clear_bg {
        let cuv = vec2<f32>(1.0 - uv.x, uv.y);
        var c = cam(cuv);
        // The key reads the camera as it is; the rotoscope only restyles.
        let a = cam_key(c, cam_person(cuv));
        if cm_all >= 4 {
            c = cam_roto(cuv, 0.0);
        }
        // Green / blue screen: pull the screen's colour out of the edges.
        let key = i32(u.cam4.z + 0.5);
        if key == 1 {
            c.g = min(c.g, max(c.r, c.b) * 1.05);
        } else if key == 2 {
            c.b = min(c.b, max(c.r, c.g) * 1.05);
        }
        let k = clamp(u.cam4.y, 0.0, 1.0) * a;
        if cmode == 1 {
            let sl = dot(col, vec3<f32>(0.2126, 0.7152, 0.0722));
            col += c * k * (1.0 - smoothstep(0.04, 0.5, sl));
        } else {
            col = mix(col, c, k);
        }
    }
    return vec4f(col, cover);
}

// The finished frame before grain: FX, bloom, tone map, vignette, cut flash
// and master. rgb = colour, a = the dancer's coverage (transparent mode).
// Shared by fs_main and the limiter's measure (fs_lum).
fn graded(scr_uv: vec2<f32>) -> vec4<f32> {
    // Negative FX selects a venue film before the common safety limiter.
    // Fit independently for each surface. Portrait is stored clockwise.
    if u.fx < 0.0 {
        let aspect = u.res_x / max(u.res_y, 1.0);
        let portrait = aspect < 1.0;
        let ratio = aspect / select(16.0 / 9.0, 9.0 / 16.0, portrait);
        let p = (scr_uv - 0.5) * max(vec2<f32>(1.0), vec2<f32>(ratio, 1.0 / ratio)) + 0.5;
        if any(p < vec2<f32>(0.0)) || any(p > vec2<f32>(1.0)) {
            return vec4<f32>(0.0, 0.0, 0.0, 1.0);
        }
        var q = select(p, vec2<f32>(1.0 - p.y, p.x), portrait);
        q.y = (clamp(q.y, 0.5 / 720.0, 719.5 / 720.0) + select(0.0, 1.0, portrait)) * 0.5;
        return vec4<f32>(textureSampleLevel(ext_tex, samp, q, 0.0).rgb * u.master, 1.0);
    }
    let fxm = i32(u.fx + 0.5);
    let amt = clamp(u.fx_amt, 0.0, 1.0);
    let clear_bg = u.misc4.x > 0.5;
    let film = select(clamp(u.post4.x, 0.0, 1.0), 0.0, clear_bg);
    var pixel = scene_pixel(scr_uv, fxm, amt, film, clear_bg);
    // At half strength, interpolating mirror coordinates samples an
    // entire half-screen from the centre column. Instead, dissolve the
    // two views including their bloom and premultiplied dancer coverage.
    if u.look4.z > 0.0 {
        let original = scene_pixel(scr_uv, 0, 0.0, film, clear_bg);
        pixel = mix(pixel, original, u.look4.z);
    }
    var col = pixel.rgb;
    let cover = pixel.a;
    if film > 0.0 {
        col = mix(col, film_print(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0))), film);
    }
    let lk = select(clamp(u.post4.y, 0.0, 1.0), 0.0, clear_bg);
    if lk > 0.0 {
        // Screen blend: the leak lifts the dark parts, never clips the lit.
        // Deep blacks lift less, so a dark scene keeps its black.
        let dark = 0.45 + 0.55 * smoothstep(0.0, 0.12, dot(col, vec3<f32>(0.2126, 0.7152, 0.0722)));
        let l = clamp(leaks(scr_uv) * 0.45 * lk * dark, vec3<f32>(0.0), vec3<f32>(1.0));
        col = 1.0 - (1.0 - clamp(col, vec3<f32>(0.0), vec3<f32>(1.0))) * (1.0 - l);
    }
    // Vignette and grain use screen-space uv so edges darken the same under FX.
    let scr = scr_uv - 0.5;
    col *= 1.0 - 0.9 * dot(scr, scr) * 1.6;
    if !clear_bg {
        col += u.flash * u.flash * 0.35;
    }
    return vec4<f32>(col * u.master, cover);
}

// Photosensitive-safe measure, one pixel, run just before present while the
// switch is on: the frame's average displayed luminance on a 16x9 grid.
// Darkening passes freely; brightening may rise only `rate` a second, and
// the gain present applies holds the frame to that (WCAG 2.3.1: no more than
// three flashes a second). It catches every scene's own flashes, not only
// the strobe and flash cues the render loop turns off.
@fragment
fn fs_lum(in: VsOut) -> @location(0) vec4<f32> {
    var sum = 0.0;
    for (var j = 0; j < 9; j++) {
        for (var i = 0; i < 16; i++) {
            let p = (vec2<f32>(f32(i), f32(j)) + 0.5) / vec2<f32>(16.0, 9.0);
            let c = clamp(graded(p).rgb, vec3<f32>(0.0), vec3<f32>(1.0));
            sum += dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
        }
    }
    let l = sum / 144.0;
    var r = lum.ref_l;
    if r < 0.0 || r != r {
        r = l;
    }
    r = min(l, r + lum.rate * clamp(u.dt, 0.0, 0.1));
    lum.ref_l = r;
    lum.gain = select(1.0, clamp(r / l, 0.0, 1.0), l > r + 1e-4);
    return vec4<f32>(l, r, 0.0, 1.0);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let g = graded(in.uv);
    let gain = select(1.0, lum.gain, lum.on > 0.5);
    if u.fx < 0.0 { return vec4<f32>(g.rgb * gain, 1.0); }
    var col = g.rgb * gain;
    let cover = g.a * gain;
    let clear_bg = u.misc4.x > 0.5;
    // Grain fades out in the blacks — flat noise there shimmers as a dirty
    // texture, speckles a blacked-out screen, and costs encoders bits on
    // pure noise. Real film grain vanishes in deep shadow anyway.
    let peak = max(col.r, max(col.g, col.b));
    // Film: heavier grain, strongest in the mid-tones as on a print, in
    // clumps a couple of pixels across.
    let film = select(clamp(u.post4.x, 0.0, 1.0), 0.0, clear_bg);
    let gpx = in.uv * vec2<f32>(u.res_x, u.res_y);
    let gseed = floor(fract(u.time * 7.0) * 997.0);
    let mid = 1.0 - abs(peak - 0.45) * 1.6;
    let gamt = 0.012 + film * 0.022 * clamp(mid, 0.2, 1.0);
    col += (hash21(floor(gpx) + gseed) - 0.5) * gamt * smoothstep(0.0, 0.08, peak);
    if clear_bg {
        // Premultiplied out: anything lit (glow, bloom) earns alpha too, so
        // additive light reads over a camera feed instead of going grey.
        col = max(col, vec3<f32>(0.0));
        let a = clamp(max(cover * u.master, max(col.r, max(col.g, col.b))), 0.0, 1.0);
        return vec4<f32>(col, a);
    }
    // The surface is usually sRGB, so let the hardware do the encode.
    return vec4<f32>(max(col, vec3<f32>(0.0)), 1.0);
}
