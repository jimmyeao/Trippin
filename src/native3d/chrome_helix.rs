//! chrome_helix_3d: `unity_chrome_helix` (ChromeHelixShow.cs) natively. A
//! ribbon of chrome slats twisting along a slow curve through the dark,
//! each slat edged with a fine light strip; two long light bars beside it
//! and a comet riding down it on every beat, seen as glints in the chrome.
//!  - Shape: the bass tightens the twist (winds up on the drop, relaxes in
//!    breakdowns).
//!  - Motion: the slats flow along the curve on the energy clock; the comet
//!    runs towards the camera on each beat; the side bars swing slowly.

use std::f32::consts::PI;

use super::lit::{self, Lit, Look, mix3, scale3, wrap};
use super::mesh::{self, MeshData, V3, add, norm, sub};
use super::rx::{Rx, follow, repeat};
use super::show::{Frame, Pal, Show};
use super::xf::{Xf, euler, look_rotation, m3_mul};
use crate::showparams::ParamDef;

const NS: usize = 110;
const GAP: f32 = 0.42;
const S0: f32 = 0.0;
const SPAN: f32 = NS as f32 * GAP;

const M_SLAT: usize = 0;
const M_STRIP: usize = 1;
const M_FLOOR: usize = 2;
const M_BAR: usize = 3;

const LOOK: Look = Look { classic_a: [0.55, 0.8, 1.0], classic_b: [1.0, 0.95, 0.9], spots: [0.15, 0.65, 0.45] };

fn path(s: f32) -> V3 {
    [(s * 0.14).sin() * 2.4, 1.7 + (s * 0.09 + 1.0).sin() * 0.6, s]
}

pub struct ChromeHelix {
    lit: Lit,
    twist: f32,
    kick: f32,
    spin: f32,
}

impl Default for ChromeHelix {
    fn default() -> Self {
        Self { lit: Lit::default(), twist: 20.0, kick: 0.0, spin: 0.0 }
    }
}

impl Show for ChromeHelix {
    fn shader(&self) -> &'static str {
        lit::SHADER
    }

    fn build(&mut self) -> Vec<MeshData> {
        self.lit.meshes(vec![
            mesh::rounded_box([2.5, 0.14, 0.32], 0.055, 2),
            mesh::rounded_box([2.46, 0.035, 0.045], 0.01, 1),
            mesh::rounded_box([80.0, 0.2, 120.0], 0.0, 1),
            mesh::lit_tube(&[[0.0; 3], [0.0, 0.0, SPAN]], 0.035, 64, 10),
        ])
    }

    fn params(&self) -> Vec<ParamDef> {
        Lit::params()
    }

    fn set_params(&mut self, v: &[f32]) {
        self.lit.set_params(v);
    }

    fn cut_in(&mut self) {
        self.lit.cut_in();
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        let dt = dt.clamp(1e-4, 1.0 / 20.0);
        self.lit.tick(rx, pal, &LOOK, dt, out);
        let (b, calm) = (rx.beat_s, rx.calm);
        self.kick = rx.kick; // already a hit envelope (rx.rs): no second follow
        let gain = rx.gain(0.75, 1.3) * self.lit.knobs.glow;
        let want_twist = {
            let t = 16.0 + 12.0 * (rx.bass_fast * 1.3).clamp(0.0, 1.0);
            t + (12.0 - t) * calm
        };
        self.twist = follow(self.twist, want_twist, 3.0, 1.2, dt);
        let ph = b - b.floor();
        let accent = if repeat(b, 4.0) < 1.0 { 1.0 } else { 0.65 };
        let amp = (0.6 + 0.8 * self.kick) * accent * (1.0 - calm);
        // The comet: from the far end to the near on each beat, eased out.
        let cs = (SPAN - 2.0) + (1.5 - (SPAN - 2.0)) * (1.0 - (1.0 - ph) * (1.0 - ph));
        let ci = amp * (-ph * 1.4).exp();
        // Advance an integer number of six-slat colour repeats per
        // clock wrap. Carry the strip colour through every pitch crossing.
        let travel_pitch = self.lit.travel * (3414.0 / 4096.0);
        let flow = travel_pitch.fract() * GAP;
        // A slow roll of the whole ribbon, reversing with the phrase.
        self.spin += dt * 4.0 * (b / 32.0 * PI).sin();
        let (col_a, col_b) = (self.lit.col_a, self.lit.col_b);
        // Each kick sends a wave of opening slats along the ribbon over the
        // beat, one way on even phrases and back on odd ones (the twist
        // itself is slow; this is the kick you can see).
        let fwd = (b / 32.0 * PI).sin() >= 0.0;
        let wave_at = if fwd { S0 + ph * SPAN } else { S0 + (1.0 - ph) * SPAN };
        let wave_amp = 39.0 * self.kick * (1.0 - calm);

        for i in 0..NS {
            let mut s_pos = S0 + i as f32 * GAP - flow;
            if s_pos < S0 {
                s_pos += SPAN;
            }
            let p = path(s_pos);
            let t = norm(sub(path(s_pos + 0.05), path(s_pos - 0.05)));
            // Euler angles are degrees. Give the whole visible span a
            // torsional push as well as the narrower travelling wave.
            let dw = (s_pos - wave_at) / 4.2;
            let torque = (s_pos * 0.39 + self.spin.to_radians()).sin() * 0.88;
            let th = (s_pos - 12.0) * self.twist + self.spin + wave_amp * (torque + (-dw * dw).exp());
            let q = m3_mul(&look_rotation(t, [0.0, 1.0, 0.0]), &euler(0.0, 0.0, th));
            let m = Xf::tr(p, q);
            Lit::draw(out, M_SLAT, m, lit::STRIP_CHROME);
            let near = (-(s_pos - cs).abs() / 1.3).exp() * ci;
            let edge_fade = (s_pos / 2.0).clamp(0.0, 1.0) * ((SPAN - s_pos) / 4.0).clamp(0.0, 1.0);
            let level = (0.3 + 1.4 * near + 0.15 * calm) * gain * 2.4 * edge_fade;
            let col = if (i + travel_pitch.floor() as usize) % 6 < 3 { col_a } else { col_b };
            Lit::draw_emit(out, M_STRIP, m.then(&Xf::t([0.0, 0.086, 0.12])), lit::NEON, Lit::emit(col, level, 1.0));
        }
        // Light: two long bars beside the curve, and the comet itself.
        let cast = self.lit.knobs.cast;
        let sw = (b / 32.0 * PI).sin() * 0.8;
        let bar = (1.4 + 0.6 * rx.lum + 0.8 * calm) * gain * cast;
        let b1 = [-4.6 + sw, 4.6, 0.0];
        let b2 = [4.7 - sw, 0.1, 0.0];
        self.lit.light(b1, add(b1, [0.0, 0.0, SPAN]), scale3(mix3(col_a, [0.42, 0.61, 1.0], 0.25), bar), 0.98);
        self.lit.light(b2, add(b2, [0.0, 0.0, SPAN]), scale3(col_b, bar), 0.88);
        // The bars themselves, so their glints have a source.
        Lit::draw_emit(out, M_BAR, Xf::t(b1), lit::NEON, Lit::emit(col_a, 0.9 * gain, 1.0));
        Lit::draw_emit(out, M_BAR, Xf::t(b2), lit::NEON, Lit::emit(col_b, 0.75 * gain, 1.0));
        // A broad softbox high over the ribbon: the chrome's gradients.
        self.lit.light([0.0, 8.0, 0.0], [0.0, 8.0, SPAN], scale3(mix3(col_b, [1.0; 3], 0.5), bar * 0.95), 2.4);
        let cp = path(cs);
        self.lit.light(sub(cp, [0.0, 0.0, 0.6]), add(cp, [0.0, 0.0, 0.6]), scale3(col_b, ci * 3.0 * gain * cast), 0.15);
        Lit::draw(out, M_FLOOR, Xf::t([0.0, -0.7, 30.0]), lit::BLACK);
        self.lit.finish(out, rx, pal, 45.0, 0.0025, 0.02, 0.5);

        // Stay on the low rail's side, high enough to see over it. The
        // other rail now runs behind the slats throughout the whole shot.
        let sb = self.lit.shot(b);
        let swing = (self.lit.travel * PI / 32.0).sin();
        let (z, rise, along) = match wrap(sb, 3) {
            1 => (18.0, 5.5, -3.5),
            2 => (13.0, 7.0, 5.5),
            _ => (15.0, 4.8, -7.0),
        };
        let look = path(z + 2.0 * swing);
        let pos = add(look, [6.4 + swing, rise + 0.6 * swing, along + 2.0 * swing]);
        self.lit.camera(out, pos, look, dt, 2.0, 43.0);
        out.cam.pos[1] = out.cam.pos[1].max(5.8);
    }
}
