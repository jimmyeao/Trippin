// Shared by every scene and by present.wgsl (prepended before compiling).
// Must match `Uniforms` in src/render.rs.

struct U {
    time: f32,
    dt: f32,
    res_x: f32,
    res_y: f32,
    bass: f32,
    mid: f32,
    high: f32,
    energy: f32,
    onset: f32,
    kick: f32,
    beat: f32,        // beat position; fract(beat) == beat_phase
    beat_phase: f32,
    bar_phase: f32,   // 0..1 through the bar
    bpm: f32,
    build: f32,       // >0 building, <0 dropping away
    scene_time: f32,
    intensity: f32,   // overall drive 0..1
    hue: f32,         // palette offset, changes on each cut
    seed: f32,
    flash: f32,       // 1 on a cut, decays
    flow: f32,        // smooth beat clock for motion (never jumps); use for travel
    master: f32,      // overall brightness (blackout fades to 0)
    fx: f32,          // post effect mode (see present.wgsl / Fx in config.rs)
    fx_amt: f32,      // post effect strength 0..1 (uv blend in present.wgsl)
    spectrum: array<vec4<f32>, 8>,
    wave: array<vec4<f32>, 16>,   // 64 time-domain samples, -1..1 (scope scenes)
    // Set by the renderer from the scene header, not the director:
    bloom: f32,       // `// @bloom <amt>` — 0 = off (older scenes unchanged)
    tonemap: f32,     // `// @tonemap agx` — 0 ACES, 1 AgX
    frame: f32,       // frame counter (wraps) — animates blue-noise dither
    calm: f32,        // 0 = beats playing, 1 = breakdown (no drums); smoothed
    // Synesthesia-style four-band vocabulary. Components are
    // (bass 20-150 Hz, mid 150 Hz-2 kHz, mid-high 2-6 kHz, high 6-16 kHz).
    lvl4: vec4<f32>,  // loudness 0..1
    hits4: vec4<f32>, // transient spikes 0..1, decaying ~0.15 s
    pres4: vec4<f32>, // slow presence 0..1 (~1.5 s): swells, not notes
    // Energy clocks, in beats: x whole mix, y bass, z mid, w high. They run
    // at tempo speed scaled by how loud the band is — crawl in quiet parts,
    // surge on the drop. Smooth (built from smoothed levels): safe to drive
    // camera travel, rotation and flow with. Like u.flow, wrap at 4096.
    clock4: vec4<f32>,
    // x: 1 = transparent background (present writes alpha); yzw spare.
    misc4: vec4<f32>,
    // The Unity show's Brightness, Saturation, Hue shift (turns); w spare.
    // Identity (1, 1, 0, 0) for every other scene. See ext_look.
    look4: vec4<f32>,
    // The camera layer (present.wgsl): mode (0 off, 1 behind, 2 in front),
    // strength, key (0 none, 1 green, 2 blue, 3 dark), key tolerance.
    cam4: vec4<f32>,
    // The rotoscope look (cam_roto): amount, ink, detail, colour bands; then
    // x: palette colour, yzw spare.
    roto4: vec4<f32>,
    roto5: vec4<f32>,
    // The lens and film finish (lens.wgsl, present.wgsl), each 0..1:
    // glare, flare, rays, dispersion (negative skips default RGB split)
    // then film, light leaks, glitch, and
    // w = 1 when the lens pass ran this frame.
    lens4: vec4<f32>,
    post4: vec4<f32>,
    // Eased audio, the same vocabulary as the native 3D shows (rx.rs). Use
    // these for SHAPE (never feed them into a motion integrator):
    rx4: vec4<f32>,   // kick, snare, tension (build), impact (drop)
    rx5: vec4<f32>,   // beat (bar-aligned, continuous), bass, hats, mids
    spec_e: array<vec4<f32>, 8>, // the spectrum eased + auto-gained (spec_eased)
    wave_e: array<vec4<f32>, 16>, // the waveform eased + auto-gained (wave_eased)
};

@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var prev_tex: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;
// 256×1 gradient LUT — the user-selected global palette (WLED-style).
@group(0) @binding(3) var pal_tex: texture_2d<f32>;
// Tileable 64³ RGBA8 noise volume (src/gfx.rs): R Perlin-Worley, G Worley
// fbm (4 cells), B smooth Perlin fbm (4 cells), A Worley fbm (8 cells).
// Period 1 in uvw — sample through tnoise(). Measured distributions
// (p05 / p50 / p95): R .15/.22/.44 (skewed low — billows), G .29/.48/.68,
// B .37/.50/.64 (narrow — stretch it), A .30/.48/.68.
@group(0) @binding(4) var noise_tex: texture_3d<f32>;
// 64² void-and-cluster blue noise (R8) — sample through bluen().
@group(0) @binding(5) var blue_tex: texture_2d<f32>;
// Repeat-addressed linear sampler for the noise volumes.
@group(0) @binding(6) var rsamp: sampler;
// Half-res bloom of the previous stage (present.wgsl adds it back).
@group(0) @binding(7) var bloom_tex: texture_2d<f32>;
// External frame (Spout in, e.g. the Unity stage) — black when nothing's
// connected. Scenes sample it with ext_frame().
@group(0) @binding(8) var ext_tex: texture_2d<f32>;
// Video clip frames for `video_*` scenes (src/video.rs): two frames stacked
// (top/bottom halves). Sample through vid(), which blends them.
@group(0) @binding(9) var vid_tex: texture_2d<f32>;
// The track playing now ("Artist - Title", or the DJ name / TRIPPIN when
// nothing is detected) as a coverage mask from the left edge; u.look4.w is
// the fraction of the width it covers. Sample through title_mask().
@group(0) @binding(10) var title_tex: texture_2d<f32>;
// The logo scene's image (the scene's own pick, else the branding logo, else
// the Trippin logo), fitted inside a square with transparent padding,
// straight alpha. Sample through logo().
@group(0) @binding(12) var logo_tex: texture_2d<f32>;
// The webcam (Settings > Camera), display-referred; black with no camera.
// Sample through cam().
@group(0) @binding(13) var cam_tex: texture_2d<f32>;

// The webcam at uv in 0..1 (y down), as the camera sees it: flip x for a
// selfie view. Display-referred: pass it through untonemap() in a scene.
fn cam(uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(cam_tex, samp, clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rgb;
}

// The person cut-out at uv (1 = the person, 0 = the room): the
// segmentation model's mask, when something asked for it (the Person key,
// or the dancer as you); 1 everywhere otherwise.
fn cam_person(uv: vec2<f32>) -> f32 {
    return textureSampleLevel(cam_tex, samp, clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).a;
}

// The webcam at a blur level (`lod` 0 = sharp, 1 = half size, ... up to
// CAM_MIPS - 1), blended between levels so a slider glides.
fn cam_lod(uv: vec2<f32>, lod: f32) -> vec3<f32> {
    let q = clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0));
    let l = clamp(lod, 0.0, 2.999);
    let l0 = floor(l);
    let a = textureSampleLevel(cam_tex, samp, q, l0).rgb;
    let b = textureSampleLevel(cam_tex, samp, q, l0 + 1.0).rgb;
    return mix(a, b, l - l0);
}

// The webcam rotoscoped (display-referred, like cam()), set by the
// Rotoscope controls (u.roto4/roto5): the colour flattened into cel bands
// from a smoothed copy, ink outlines found on a blurred copy (so only the
// big shapes are traced), mixed over the plain camera by the amount.
// `ink_boost` thickens the ink on top of the setting (scenes put the music
// there).
fn cam_roto(uv: vec2<f32>, ink_boost: f32) -> vec3<f32> {
    let amt = clamp(u.roto4.x, 0.0, 1.0);
    let ink = clamp(u.roto4.y + ink_boost, 0.0, 2.0);
    let detail = clamp(u.roto4.z, 0.0, 1.0);
    let bands = clamp(u.roto4.w, 2.0, 8.0);
    let w = vec3<f32>(0.299, 0.587, 0.114);
    // Outlines: Sobel on a blurred copy; low detail = blurrier, fewer lines.
    let lod_e = mix(2.4, 0.4, detail);
    let d = exp2(lod_e) / vec2<f32>(1280.0, 720.0) * (0.8 + 1.4 * ink);
    let s00 = dot(cam_lod(uv + d * vec2<f32>(-1.0, -1.0), lod_e), w);
    let s10 = dot(cam_lod(uv + d * vec2<f32>(0.0, -1.0), lod_e), w);
    let s20 = dot(cam_lod(uv + d * vec2<f32>(1.0, -1.0), lod_e), w);
    let s01 = dot(cam_lod(uv + d * vec2<f32>(-1.0, 0.0), lod_e), w);
    let s21 = dot(cam_lod(uv + d * vec2<f32>(1.0, 0.0), lod_e), w);
    let s02 = dot(cam_lod(uv + d * vec2<f32>(-1.0, 1.0), lod_e), w);
    let s12 = dot(cam_lod(uv + d * vec2<f32>(0.0, 1.0), lod_e), w);
    let s22 = dot(cam_lod(uv + d * vec2<f32>(1.0, 1.0), lod_e), w);
    let gx = s20 + 2.0 * s21 + s22 - s00 - 2.0 * s01 - s02;
    let gy = s02 + 2.0 * s12 + s22 - s00 - 2.0 * s10 - s20;
    let thr = mix(0.2, 0.07, detail);
    let edge = smoothstep(thr, thr * 2.0, length(vec2<f32>(gx, gy)));
    // Cel bands on a smoothed copy, the colour kept, its shading flattened.
    let c = cam_lod(uv, mix(1.8, 0.4, detail));
    let l = dot(c, w);
    let x = l * bands;
    let lq = (floor(x) + smoothstep(0.4, 0.6, fract(x))) / bands;
    var col = c * (lq + 0.06) / (l + 0.06);
    let p = palette(fract(lq * 0.7 + u.clock4.x * 0.01));
    col = mix(col, p * p * (0.02 + 1.4 * lq * lq + 0.2 * lq), clamp(u.roto5.x, 0.0, 1.0));
    col *= 1.0 - min(0.4 + 0.6 * ink, 1.0) * edge;
    return mix(cam(uv), col, amt);
}

// The logo at uv in 0..1 across its square (y top to bottom): rgb and
// coverage, 0 outside the square.
fn logo(uv: vec2<f32>) -> vec4<f32> {
    if any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) {
        return vec4<f32>(0.0);
    }
    return textureSampleLevel(logo_tex, samp, uv, 0.0);
}

// Coverage 0..1 of the title text at uv in 0..1 across the text's own box
// (x along the line, y top to bottom); 0 outside it.
fn title_mask(uv: vec2<f32>) -> f32 {
    if any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) {
        return 0.0;
    }
    return textureSampleLevel(title_tex, samp, vec2<f32>(uv.x * max(u.look4.w, 0.0005), uv.y), 0.0).r;
}

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

// Fullscreen triangle.
@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> VsOut {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var o: VsOut;
    o.pos = vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
    o.uv = vec2<f32>(p.x, 1.0 - p.y);
    return o;
}

const PI: f32 = 3.14159265;
const TAU: f32 = 6.28318531;

fn aspect() -> f32 { return u.res_x / u.res_y; }

// uv (0..1) -> centred coords, y in -1..1, x scaled by aspect.
fn centred(uv: vec2<f32>) -> vec2<f32> {
    return (uv - 0.5) * vec2<f32>(aspect(), 1.0) * 2.0;
}

fn uncentred(p: vec2<f32>) -> vec2<f32> {
    return p / vec2<f32>(aspect(), 1.0) * 0.5 + 0.5;
}

fn prev(uv: vec2<f32>) -> vec3<f32> {
    return finite(textureSampleLevel(prev_tex, samp, uv, 0.0).rgb);
}

// Replace NaN/Inf with 0. One bad pixel would otherwise live forever in the
// feedback loop and get smeared across the screen by zooming scenes.
fn finite(c: vec3<f32>) -> vec3<f32> {
    let bad = (c != c) | (abs(c) > vec3<f32>(1e6));
    return select(c, vec3<f32>(0.0), bad);
}

// atan2 that is defined at the origin (GPU atan2(0, 0) is undefined).
fn angle(p: vec2<f32>) -> f32 {
    return atan2(p.y, p.x + 1e-9);
}

// Spectrum 0..1 across 32 log-spaced bins; x in 0..1.
fn spec(x: f32) -> f32 {
    let f = clamp(x, 0.0, 0.999) * 32.0;
    let i = u32(f);
    let a = u.spectrum[i / 4u][i % 4u];
    let j = min(i + 1u, 31u);
    let b = u.spectrum[j / 4u][j % 4u];
    return mix(a, b, fract(f));
}

// Time-domain audio sample: -1..1 across 64 samples of the last ~21 ms;
// x in 0..1 maps left (older) to right (newest). The real waveform.
fn wave(x: f32) -> f32 {
    let f = clamp(x, 0.0, 0.999) * 64.0;
    let i = u32(f);
    let a = u.wave[i / 4u][i % 4u];
    let j = min(i + 1u, 63u);
    let b = u.wave[j / 4u][j % 4u];
    return mix(a, b, fract(f));
}

// Beat-locked LFOs on the smooth tempo clock: 0..1, one cycle per `beats`
// beats (1, 2, 4, 8...). Sine and triangle.
fn bpm_sin(beats: f32) -> f32 {
    return 0.5 - 0.5 * cos(TAU * u.flow / beats);
}

fn bpm_tri(beats: f32) -> f32 {
    return 1.0 - abs(fract(u.flow / beats) * 2.0 - 1.0);
}

// A fresh random 0..1 each beat, and a 0/1 that flips each beat.
fn random_on_beat() -> f32 {
    return hash21(vec2<f32>(floor(u.beat), 91.7));
}

fn toggle_on_beat() -> f32 {
    return f32(i32(floor(u.beat)) & 1);
}

// Sharp pulse at each beat, decaying through it. In a breakdown (no drums)
// the beat clock keeps ticking, but flashing to it looks wrong — the pulse
// melts into a slow, steady level instead.
fn beat_pulse(sharpness: f32) -> f32 {
    return mix(exp(-u.beat_phase * sharpness), 0.25, u.calm);
}

// The kick as a shape envelope: rises over the first ~8% of each beat and
// eases off before the next, scaled by the auto-gained bass level, so it
// follows what the music does and goes still in a breakdown. Smooth, unlike
// hits4's one-frame attack. For shape (size, reach, thickness), not light.
fn kick_swell() -> f32 {
    let ph = fract(u.beat_phase);
    return smoothstep(0.0, 0.08, ph) * exp(-3.5 * ph) * 1.3 * u.lvl4.x * (1.0 - 0.85 * u.calm);
}

// A ring that leaves the centre on each beat and travels out across it (r: 0
// at the centre, 1 at the edge of the form), fading as it goes; scaled like
// kick_swell. For pushing shape outward or upward as a wave.
fn beat_ring(r: f32, width: f32) -> f32 {
    let ph = fract(u.beat_phase);
    let x = (r - ph * 1.2) / width;
    let fade = smoothstep(0.0, 0.05, ph) * (1.0 - ph) * (1.0 - ph);
    return exp(-x * x) * fade * u.lvl4.x * (1.0 - 0.85 * u.calm);
}

fn rot(a: f32) -> mat2x2<f32> {
    let c = cos(a);
    let s = sin(a);
    return mat2x2<f32>(c, s, -s, c);
}

// Global palette LUT, shifted by the director's hue. The sampler is
// MirrorRepeat, so t outside 0..1 ping-pongs back through the gradient —
// seamless even for non-cyclic palettes.
fn palette(t: f32) -> vec3<f32> {
    return textureSampleLevel(pal_tex, samp, vec2<f32>(t + u.hue, 0.5), 0.0).rgb;
}

// Integer PCG hash: stable at any coordinate magnitude (float hashes go
// blocky once inputs get large).
fn pcg(v: u32) -> u32 {
    let s = v * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}

fn hash21(p: vec2<f32>) -> f32 {
    let i = vec2<i32>(floor(p));
    return f32(pcg(u32(i.x) + pcg(u32(i.y)))) / 4294967295.0;
}

fn hash22(p: vec2<f32>) -> vec2<f32> {
    let n = hash21(p);
    return vec2<f32>(n, hash21(p + vec2<f32>(n * 7919.0, 1.0)));
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let w = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash21(i), hash21(i + vec2<f32>(1.0, 0.0)), w.x),
        mix(hash21(i + vec2<f32>(0.0, 1.0)), hash21(i + vec2<f32>(1.0, 1.0)), w.x),
        w.y
    );
}

fn fbm(p_in: vec2<f32>) -> f32 {
    var p = p_in;
    var v = 0.0;
    var a = 0.5;
    for (var i = 0; i < 5; i++) {
        v += a * noise(p);
        p = rot(0.5) * p * 2.02 + 17.0;
        a *= 0.5;
    }
    return v;
}

// ---- 2026 tier helpers ----------------------------------------------------

// All four noise channels at p (period 1). One fetch ≈ 8 hash-noise calls.
fn tnoise(p: vec3<f32>) -> vec4<f32> {
    return textureSampleLevel(noise_tex, rsamp, p, 0.0);
}

// Blue-noise value 0..1 at a pixel, re-rolled each frame by a golden-ratio
// offset — dither ray-march start offsets with this instead of white hash
// noise: far less visible grain for the same step count.
fn bluen(frag: vec2<f32>) -> f32 {
    let t = textureLoad(blue_tex, vec2<i32>(frag) & vec2<i32>(63), 0).r;
    return fract(t + u.frame * 0.61803398875);
}

// Schlick Fresnel with base reflectance f0.
fn fresnel(f0: f32, cos_t: f32) -> f32 {
    return f0 + (1.0 - f0) * pow(1.0 - clamp(cos_t, 0.0, 1.0), 5.0);
}

// GGX normal distribution × approximate visibility: a compact specular lobe
// for analytic lights (n·h, n·l, roughness).
fn ggx(nh: f32, nl: f32, rough: f32) -> f32 {
    let a = rough * rough;
    let a2 = a * a;
    let d = nh * nh * (a2 - 1.0) + 1.0;
    return a2 / (PI * d * d) * nl * 0.25 / max(0.25 * a + 0.75 * nl, 1e-3);
}

// Camera basis: ray through screen point p (centred(), y-DOWN — flipped here)
// from ro looking at ta, focal length fl.
fn cam_ray(p: vec2<f32>, ro: vec3<f32>, ta: vec3<f32>, roll: f32, fl: f32) -> vec3<f32> {
    let f = normalize(ta - ro);
    let up = vec3<f32>(sin(roll), cos(roll), 0.0);
    let r = normalize(cross(up, f));
    let v = cross(f, r);
    return normalize(r * p.x - v * p.y + f * fl);
}

// ---- Lasers through fog-machine smoke (2D, screen space) ------------------

// Billowing smoke density 0..1 at screen point p: large domain-warped
// clouds drifting slowly upward, with real gaps (dark air) between them.
fn smoke2d(p: vec2<f32>, t: f32) -> f32 {
    let q = vec3<f32>(p * 0.28 + vec2<f32>(0.0, t * 0.02), t * 0.006);
    let w = tnoise(q * 0.7 + 0.3).b - 0.5;
    let w2 = tnoise(q * 0.7 + 1.7).b - 0.5;
    let q2 = q + vec3<f32>(w, w2, 0.0) * 0.5;
    let big = tnoise(q2).b * 0.65 + tnoise(q2 * 2.3 + 0.5).b * 0.35;
    let fine = tnoise(q2 * 5.0 + 0.9).r;
    // B channel spans ~0.37..0.64: stretch, then carve gaps.
    let d = clamp((big - 0.5) * 4.0 + 0.5, 0.0, 1.0);
    return smoothstep(0.25, 0.85, d) * (0.75 + 0.5 * fine);
}

// One laser beam from origin o along angle ang (y-down screen coords).
// Returns (thin core, wide scatter halo) — the caller multiplies the core
// by the smoke density (a laser is only visible where there's smoke to
// scatter it) and uses the halo to light the smoke around the beam.
fn laser_line(p: vec2<f32>, o: vec2<f32>, ang: f32) -> vec2<f32> {
    let d = p - o;
    let dir = vec2<f32>(cos(ang), sin(ang));
    let along = dot(d, dir);
    if along < 0.0 {
        return vec2<f32>(0.0);
    }
    let perp = abs(d.x * dir.y - d.y * dir.x);
    let px = 1.0 / u.res_y;
    // Real lasers barely diverge: ~1.5 px core, widening a touch far out.
    let w = px * (1.3 + along * 2.0);
    let core = exp(-perp * perp / (w * w));
    // Scatter: a tight glow plus a broad one that lights whole clouds.
    let halo = exp(-perp / (0.012 + along * 0.02)) + 0.35 * exp(-perp / (0.08 + along * 0.1));
    return vec2<f32>(core, halo);
}

// ---- Video clip scenes (src/video.rs) ------------------------------------

// The clip frame at uv (0..1, y down), blended between the two decoded
// frames around the play head (u.misc4.y = weight of the lower slot), so
// slow playback glides instead of stepping. Display-referred colour.
fn vid(uv: vec2<f32>) -> vec3<f32> {
    // Half a texel in from each slot's edge: no bleed between the frames.
    let q = vec2<f32>(clamp(uv.x, 0.0, 1.0), clamp(uv.y, 0.0007, 0.9993) * 0.5);
    let a = textureSampleLevel(vid_tex, samp, q, 0.0).rgb;
    let b = textureSampleLevel(vid_tex, samp, q + vec2<f32>(0.0, 0.5), 0.0).rgb;
    return mix(a, b, u.misc4.y);
}

// Undo present's exposure + ACES so footage comes out looking like itself
// (same inverse as the unity_* scenes). y is display-referred 0..1.
fn untonemap(c: vec3<f32>) -> vec3<f32> {
    let y = clamp(c, vec3<f32>(0.0), vec3<f32>(0.985));
    let a = 2.51 - 2.43 * y;
    let b = 0.03 - 0.59 * y;
    let x = (-b + sqrt(b * b + 4.0 * a * 0.14 * y)) / (2.0 * a);
    return x / (0.75 + 0.35 * u.intensity);
}

// Video with the scene's reactive camera: zoom (>1 = closer) about the
// centre, panned by `pan` (fraction of the frame), sampled with the source's
// 16:9 frame covering the output whatever its aspect.
fn vid_cam(uv: vec2<f32>, zoom: f32, pan: vec2<f32>) -> vec3<f32> {
    var d = uv - 0.5;
    // Cover: fit the shorter side.
    let ar = aspect() / (16.0 / 9.0);
    d = select(d * vec2<f32>(1.0, 1.0 / ar), d * vec2<f32>(ar, 1.0), ar < 1.0);
    return vid(0.5 + d / zoom + pan);
}

// The bright part of a display-referred colour (lights, neon, headlamps):
// what video scenes reshape, since the architecture in footage must stay put.
fn vid_hl(c: vec3<f32>) -> vec3<f32> {
    let l = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    return c * smoothstep(0.5, 0.95, l);
}

// Light streaks: the clip's highlights smeared along rays from `centre`
// (uv), `len` = fraction of the distance to the centre. Zoom-blur on the
// lights only — 12 taps, nearest weighted most. Display-referred.
fn vid_streak(uv: vec2<f32>, zoom: f32, pan: vec2<f32>, centre: vec2<f32>, len: f32) -> vec3<f32> {
    var acc = vec3<f32>(0.0);
    var wsum = 0.0;
    let j = bluen(uv * vec2<f32>(u.res_x, u.res_y));
    for (var i = 0; i < 12; i++) {
        let k = (f32(i) + j) / 12.0;
        let w = 1.0 - k;
        acc += vid_hl(vid_cam(centre + (uv - centre) * (1.0 - len * k), zoom, pan)) * w;
        wsum += w;
    }
    return acc / wsum;
}

// Pull a clip's colour toward the live palette: highlights take the palette
// hue (so palette changes read), shadows keep the footage. amt 0..1.
fn vid_grade(c: vec3<f32>, t: f32, amt: f32) -> vec3<f32> {
    let l = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    let p = palette(t);
    let tinted = l * p * p * 2.2;
    return mix(c, tinted, amt * smoothstep(0.05, 0.6, l));
}

// The Unity show's Brightness, Saturation and Hue shift controls (u.look4,
// showparams::look) on the frame the engine hands back (linear, after the
// unity_* stub undoes present's tonemap). Identity for every other scene.
fn ext_look(c: vec3<f32>) -> vec3<f32> {
    var x = c * u.look4.x;
    let l = dot(x, vec3<f32>(0.2126, 0.7152, 0.0722));
    x = max(vec3<f32>(l) + (x - vec3<f32>(l)) * u.look4.y, vec3<f32>(0.0));
    // Hue: rotate about the grey axis (Rodrigues), a turn per 1.0.
    let a = u.look4.z * 6.2831853;
    let k = vec3<f32>(0.57735027);
    x = x * cos(a) + cross(k, x) * sin(a) + k * dot(k, x) * (1.0 - cos(a));
    return max(x, vec3<f32>(0.0));
}

// ---- Eased audio (u.rx4 / u.rx5, from native3d::rx::ShaderRx) ------------
// Shaped for shape: a ~50 ms attack and a quarter-second release, so a kick
// opens a form on the beat and lets it settle (not a flash).
fn rx_kick() -> f32 { return u.rx4.x; }
// The waveform at x in 0..1, eased (~0.15 s, so it morphs rather than
// jumping each frame) and auto-gained to a peak of about 1.
fn wave_eased(x: f32) -> f32 {
    let f = clamp(x, 0.0, 0.999) * 64.0;
    let i = u32(f);
    let a = u.wave_e[i / 4u][i % 4u];
    let j = min(i + 1u, 63u);
    let b = u.wave_e[j / 4u][j % 4u];
    return mix(a, b, fract(f));
}
// The spectrum at x in 0..1 (lows to highs), eased and auto-gained per bin
// so real music fills 0..1 (raw `spec()` sits at 0.04-0.3 on real tracks):
// the one to draw bars, skylines and meters with.
fn spec_eased(x: f32) -> f32 {
    let f = clamp(x, 0.0, 0.999) * 32.0;
    let i = u32(f);
    let a = u.spec_e[i / 4u][i % 4u];
    let j = min(i + 1u, 31u);
    let b = u.spec_e[j / 4u][j % 4u];
    return mix(a, b, fract(f));
}
// Snare/clap: the mid-high transient (the backbeat), same shaping.
fn rx_snare() -> f32 { return u.rx4.y; }
// 0..1 through a build (rises while the drums are out or the energy climbs).
fn rx_tension() -> f32 { return u.rx4.z; }
// 1 on the drop, with a ~0.25 s attack, then decaying: the release.
fn rx_impact() -> f32 { return u.rx4.w; }
// Trippin's beat, continuous across tracker corrections and bar-aligned:
// rx_beat() mod 4 == 0 on the bar's one (wraps at 4096). Use it for
// formations ("a new shape every 4 bars"), never u.bar_phase for poses.
fn rx_beat() -> f32 { return u.rx5.x; }
fn rx_bass() -> f32 { return u.rx5.y; }
fn rx_hats() -> f32 { return u.rx5.z; }
fn rx_mids() -> f32 { return u.rx5.w; }
// Which formation (0..n-1) is up and how far the morph into it is: a new
// one every `bars` bars, eased over the first beat, landing on the one.
fn rx_formation(bars: f32, n: f32) -> vec2<f32> {
    let b = rx_beat() / (4.0 * bars);
    let k = floor(b);
    let into = (b - k) * 4.0 * bars;
    let e = 1.0 - pow(1.0 - clamp(into, 0.0, 1.0), 3.0);
    return vec2<f32>(k - n * floor(k / n), e);
}

// Analytic optics. Keep thin highlights soft at preview resolution.
fn bell(x: f32) -> f32 { return exp(-x*x); }
fn soft_line(d: f32, width: f32) -> f32 {
    let w = max(width, 1.16/u.res_y);
    return bell(d/w)*min(1.,width/w) + .092*bell(d/(7.*w));
}
fn show_tint(base: vec3f, position: f32) -> vec3f {
    let c = palette(position);
    return mix(base, c*c, .26);
}
// Signed travel in half-frame units. Turn a horizontal trajectory upright
// for vertical outputs, keeping the foreground subject's proportions intact.
fn travel_frame(uv: vec2f, path: vec2f) -> vec2f {
    let a = aspect();
    let shift = mix(vec2f(-path.y,path.x), path, smoothstep(.75,1.28,a));
    return (centred(uv)*vec2f(1.,-1.) - shift*vec2f(a,1.))/min(a,1.);
}
fn deep_dust(p: vec2f) -> f32 {
    let cell = floor(p);
    let h = hash22(cell);
    let star = fract(p)-.18-.64*h;
    let bright = smoothstep(.74,1.,hash21(cell+23.));
    let r = length(star);
    return bright*(bell(r*29.)+.08*bell(r*7.));
}
// Strip lights, an overhead soft box and a warm kick from below.
fn studio(r: vec3f, col: vec3f) -> vec3f {
    let strip = abs(r.x+.21*r.z);
    let edges = bell((strip-.71)*13.)+.36*bell((strip-.58)*37.);
    let top = smoothstep(.4,.9,r.y);
    return vec3f(.012,.016,.025) + (.19+.8*col)*edges
        + vec3f(.67,.78,1.)*(top*.42+bell((r.y-.31)*19.))
        + col*(.085+.48*bell((r.y+.62)*4.));
}
