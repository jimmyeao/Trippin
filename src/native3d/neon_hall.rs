//! neon_hall_3d: the Unity show `unity_neon_hall` (NeonHallShow.cs) rebuilt
//! natively, line for line where it can be. A hall of brushed steel over
//! wet concrete framed by neon-tube portals that are its only lights.
//!  - Shape: each portal's lit share of its loop is the spectrum (near =
//!    bass); a build draws the loops in, the drop lights them all.
//!  - Motion: a wave of light through the portals on every beat (far to
//!    near for two bars, then back); a slow swell in breakdowns. The hall
//!    travels forward on the energy clock (re-integrated, so Speed never
//!    jumps it).
//!  - Camera: one composition per 8 bars, swaying with the phrase.
//! The hall itself never changes shape (AGENTS §2).

use std::f32::consts::{PI, TAU};

use super::mesh::{self, MeshData, V3};
use super::rx::{Rx, follow, repeat};
use super::show::{CamRig, Draw, Frame, Pal, Show};
use crate::showparams::ParamDef;

const NP: usize = 10;
const W: f32 = 6.0;
const HGT: f32 = 4.2;
const LEN: f32 = 40.0;
const Z0: f32 = -2.0;
const STEP: f32 = 4.0;
const SPAN: f32 = NP as f32 * STEP;
const METRES_PER_BEAT: f32 = 0.5;
const HW: f32 = W / 2.0 - 0.45;
const Y0: f32 = 0.25;
const Y1: f32 = HGT - 0.45;
const TUBE_R: f32 = 0.028;
const AMBER: [f32; 3] = [1.0, 0.3, 0.04];
const WHITE: [f32; 3] = [0.78, 0.88, 1.0];

// Meshes, in `build` order.
const M_FLOOR: usize = 0;
const M_CEIL: usize = 1;
const M_WALL: usize = 2;
const M_BACK: usize = 3;
const M_RIB_SIDE: usize = 4;
const M_RIB_TOP: usize = 5;
const M_LOOP: usize = 6;
const M_CHAN: usize = 7;
const M_HAZE: usize = 8;
/// KitShow.Env(90, 0.035): two layers of drifting haze, 120 x 36 m, at
/// z +14 and -14 (palette offsets 0.15 and 0.4, the second at 0.7 density).
const HAZE_BASE: f32 = 0.035;
const HAZE: [(f32, f32, f32); 2] = [(14.0, 0.15, 1.0), (-14.0, 0.4, 0.7)];

// Shader modes (neon_hall.wgsl).
const FLOOR: f32 = 0.0;
const WALL: f32 = 1.0;
const CEIL: f32 = 2.0;
const CHAN: f32 = 3.0;
const TUBE: f32 = 4.0;
const HAZE_MODE: f32 = 5.0;

/// The show's controls, at the Unity defaults.
#[derive(Clone, Debug)]
pub struct Knobs {
    pub glow: f32,
    pub sway: f32,
    pub cast: f32,
    pub speed: f32,
    pub use_palette: f32,
    pub haze: f32,
}

impl Default for Knobs {
    fn default() -> Self {
        Self { glow: 1.0, sway: 1.0, cast: 0.12, speed: 1.0, use_palette: 1.0, haze: 1.0 }
    }
}

pub struct NeonHall {
    pub knobs: Knobs,
    rig: CamRig,
    shot: i32,
    bass: f32,
    kick: f32,
    swell: f32,
    travel: f32,
    last_clk: Option<f32>,
    share: [f32; NP],
    c_a: [f32; 3],
    c_b: [f32; 3],
}

impl Default for NeonHall {
    fn default() -> Self {
        Self {
            knobs: Knobs::default(),
            rig: CamRig::default(),
            shot: -1,
            bass: 0.0,
            kick: 0.0,
            swell: 0.0,
            travel: 0.0,
            last_clk: None,
            share: [1.0; NP],
            c_a: AMBER,
            c_b: WHITE,
        }
    }
}

/// A rounded rectangle across the hall at depth z, from the top centre
/// clockwise seen from the camera (towards +x first) and back, resampled
/// evenly so uv.y (the share of the loop) is the share of its length.
fn rounded_rect(hw: f32, y0: f32, y1: f32, z: f32, r: f32, seg: usize) -> Vec<V3> {
    let mut pts = vec![[0.0, y1, z]];
    let corners = [(hw - r, y1 - r, 90.0f32), (hw - r, y0 + r, 0.0), (-hw + r, y0 + r, -90.0), (-hw + r, y1 - r, -180.0)];
    for (cx, cy, a0) in corners {
        for k in 0..=seg {
            let a = (a0 - 90.0 * k as f32 / seg as f32).to_radians();
            pts.push([cx + r * a.cos(), cy + r * a.sin(), z]);
        }
    }
    pts.push([0.0, y1, z]);
    let d = |a: V3, b: V3| mesh::len(mesh::sub(b, a));
    let total: f32 = pts.windows(2).map(|w| d(w[0], w[1])).sum();
    let n = 160;
    let mut even = Vec::with_capacity(n + 1);
    let (mut j, mut acc) = (1usize, 0.0f32);
    for s in 0..=n {
        let want = total * s as f32 / n as f32;
        while j < pts.len() - 1 && acc + d(pts[j - 1], pts[j]) < want {
            acc += d(pts[j - 1], pts[j]);
            j += 1;
        }
        let seg_len = d(pts[j - 1], pts[j]);
        let t = if seg_len > 1e-5 { ((want - acc) / seg_len).clamp(0.0, 1.0) } else { 0.0 };
        even.push(mesh::lerp3(pts[j - 1], pts[j], t));
    }
    even
}

fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Show for NeonHall {
    fn shader(&self) -> &'static str {
        "neon_hall.wgsl"
    }

    fn build(&mut self) -> Vec<MeshData> {
        let lp = rounded_rect(HW, Y0, Y1, 0.0, 0.18, 6);
        let ch = rounded_rect(HW, Y0, Y1, 0.06, 0.18, 6);
        vec![
            mesh::rounded_box([W + 1.0, 0.2, LEN + 4.0], 0.0, 1),
            mesh::rounded_box([W + 1.0, 0.2, LEN + 4.0], 0.0, 1),
            mesh::rounded_box([0.2, HGT, LEN + 4.0], 0.0, 1),
            mesh::rounded_box([W + 1.0, HGT, 0.2], 0.0, 1),
            mesh::rounded_box([0.35, HGT, 0.5], 0.02, 2),
            mesh::rounded_box([W, 0.3, 0.5], 0.02, 2),
            mesh::tube(&lp, &vec![TUBE_R; lp.len()], 10),
            mesh::tube(&ch, &vec![0.06; ch.len()], 8),
            mesh::plane(120.0, 36.0),
        ]
    }

    fn params(&self) -> Vec<ParamDef> {
        let p = |id: &str, label: &str, min: f32, max: f32, default: f32| ParamDef {
            id: id.into(),
            label: label.into(),
            min,
            max,
            default,
        };
        // NeonHallShow's [TrippinParam]s; ids as the engine's (the field
        // name, lower-cased). Its own Speed is left out: the built-in Speed
        // re-integrates the clock the hall travels on, and has the same id.
        vec![
            p("glow", "Glow", 0.2, 2.0, 1.0),
            p("hazeamt", "Haze", 0.0, 2.0, 1.0),
            p("sway", "Sway", 0.0, 2.0, 1.0),
            p("cast", "Room light", 0.0, 0.5, 0.12),
            p("usepalette", "Palette", 0.0, 1.0, 1.0),
        ]
    }

    fn set_params(&mut self, v: &[f32]) {
        if let [glow, haze, sway, cast, use_palette] = *v {
            self.knobs = Knobs { glow, haze, sway, cast, use_palette, speed: 1.0 };
        }
    }

    fn cut_in(&mut self) {
        self.rig.snap();
        self.shot = -1;
        self.last_clk = None;
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        let k = &self.knobs;
        let dt = dt.clamp(1e-4, 1.0 / 20.0);
        let b = rx.beat_s;
        self.bass = follow(self.bass, rx.bass_fast, 16.0, 3.5, dt);
        self.kick = rx.kick; // already a hit envelope (rx.rs): no second follow
        let calm = rx.calm;
        let gain = rx.gain(0.75, 1.3) * k.glow;

        // Travel: re-integrated from the energy clock; a jump moves nothing.
        let dc = self.last_clk.map_or(0.0, |l| (rx.clk - l).clamp(0.0, 0.5));
        self.last_clk = Some(rx.clk);
        self.travel = repeat(self.travel + dc * METRES_PER_BEAT * k.speed, 400.0);
        let off = repeat(self.travel, SPAN);
        let z: [f32; NP] = std::array::from_fn(|i| Z0 + repeat(i as f32 * STEP - off, SPAN));

        // The beat's wave along the hall.
        let ph = b - b.floor();
        let bar = (b / 4.0).floor() as i32;
        let near_to_far = ((bar >> 1) % 2 + 2) % 2 == 1;
        let accent = if repeat(b, 4.0) < 1.0 { 1.0 } else { 0.6 };
        let wave_amp = (0.5 + 0.9 * self.kick + 0.6 * self.bass) * accent * (1.0 - calm);
        self.swell += dt * (0.15 + 0.1 * rx.lum);
        for i in 0..NP {
            let depth = ((z[i] - Z0) / (SPAN - STEP)).clamp(0.0, 1.0);
            let arrive = if near_to_far { depth } else { 1.0 - depth } * 0.55;
            let d = ph - arrive;
            let pulse = if d < 0.0 { (-(d / 0.035) * (d / 0.035)).exp() } else { (-d / 0.16).exp() };
            let prev = (-(ph + 1.0 - arrive) / 0.16).exp() * 0.6;
            let beat_wave = (pulse + prev) * wave_amp;
            let drift = 0.5 + 0.5 * ((self.swell - depth * 0.8) * TAU).sin();
            let wave = beat_wave + (drift * 0.8 - beat_wave) * calm;

            let spec = rx.spec_at(0.05 + 0.9 * depth);
            let mut want = 0.3 + 0.7 * (spec * 1.3).clamp(0.0, 1.0);
            want += (0.95 - want) * calm;
            want += (0.18 - want) * rx.tension * 0.8;
            want += (1.0 - want) * rx.impact;
            self.share[i] = follow(self.share[i], want, 10.0, 2.5, dt);
            let mut level = (0.35 + wave) * gain * (1.0 + rx.impact * 0.8);
            // Fade in out of the dark at the far end, where a portal reappears.
            level *= smoothstep(0.0, 1.0, ((z[i] - (Z0 + SPAN)) / -8.0).clamp(0.0, 1.0));
            out.g[4 + i] = [level * 2.2, self.share[i], z[i], 0.0];
        }
        out.g[0] = [HW, Y0, Y1, Z0];
        out.g[1] = [STEP, TUBE_R, NP as f32, 38.0];
        out.g[2] = [0.002, 0.002, 0.0025, k.cast];
        // Haze density: KitShow.Frame's (1 + 0.8 tension + 0.8 impact) x the
        // Haze control, and the shader's (0.4 + 0.6 energy).
        let haze = HAZE_BASE * (1.0 + 0.8 * rx.tension + 0.8 * rx.impact) * k.haze * (0.4 + 0.6 * rx.energy);
        out.g[3] = [self.travel, rx.flow, haze, 0.0];
        // 24..31: the palette, for the haze (Unity's TPalette).
        for i in 0..8 {
            let c = pal.0.get(i).copied().unwrap_or([1.0; 3]);
            out.g[24 + i] = [c[0], c[1], c[2], 1.0];
        }

        // Colour: the palette's two ends, eased so a change glows across.
        let want_a = mix3(AMBER, pal.hue(0.15), k.use_palette);
        let want_b = mix3(WHITE, mix3(pal.hue(0.65), [1.0; 3], 0.45), k.use_palette);
        let ck = 1.0 - (-dt * 2.0).exp();
        self.c_a = mix3(self.c_a, want_a, ck);
        self.c_b = mix3(self.c_b, want_b, ck);
        for i in 0..NP {
            let c = if i % 2 == 0 { self.c_a } else { self.c_b };
            out.g[14 + i] = [c[0], c[1], c[2], 1.0];
        }

        // The hall: fixed (architecture never changes shape).
        let d = &mut out.draws;
        d.clear();
        let mut put = |mesh: usize, at: V3, mode: f32, idx: f32| d.push(Draw::at(mesh, at, [mode, idx, 0.0, 0.0]));
        put(M_FLOOR, [0.0, -0.1, LEN / 2.0 - 2.0], FLOOR, 0.0);
        put(M_CEIL, [0.0, HGT + 0.1, LEN / 2.0 - 2.0], CEIL, 0.0);
        put(M_WALL, [-W / 2.0 - 0.1, HGT / 2.0, LEN / 2.0 - 2.0], WALL, 0.0);
        put(M_WALL, [W / 2.0 + 0.1, HGT / 2.0, LEN / 2.0 - 2.0], WALL, 0.0);
        put(M_BACK, [0.0, HGT / 2.0, LEN + 1.5], CHAN, 0.0);
        for (i, &zi) in z.iter().enumerate() {
            put(M_RIB_SIDE, [-W / 2.0 + 0.17, HGT / 2.0, zi + 0.3], CHAN, 0.0);
            put(M_RIB_SIDE, [W / 2.0 - 0.17, HGT / 2.0, zi + 0.3], CHAN, 0.0);
            put(M_RIB_TOP, [0.0, HGT - 0.15, zi + 0.3], CHAN, 0.0);
            put(M_CHAN, [0.0, 0.0, zi], CHAN, 0.0);
            put(M_LOOP, [0.0, 0.0, zi], TUBE, i as f32);
        }
        for (z, hue, dens) in HAZE {
            d.push(Draw { add: true, ..Draw::at(M_HAZE, [0.0, 10.0, z], [HAZE_MODE, hue, dens, 0.0]) });
        }

        // Shots: one composition per 8 bars, swaying with the phrase.
        let sb = (b / 32.0).floor() as i32;
        if sb != self.shot {
            self.shot = sb;
            self.rig.snap();
        }
        let u = (repeat(b, 32.0) / 32.0 * PI * 2.0).sin() * k.sway;
        let (pos, look) = match sb.rem_euclid(3) {
            1 => ([-0.8 + 0.2 * u, 0.95, 0.5], [0.5, 2.1, 18.0]),
            2 => ([0.2 * u, 2.55, -0.5], [0.0, 1.3, 22.0]),
            _ => ([0.25 * u, 1.45, -1.0], [0.0, 1.9, 20.0]),
        };
        let (p, l) = self.rig.step(pos, look, dt, 2.0);
        out.cam = super::show::Cam { pos: p, look: l, fov: 62.0 };
    }
}
