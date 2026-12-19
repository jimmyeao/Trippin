//! light_forest_3d: `unity_light_forest` (LightForestShow.cs) natively. A
//! forest of vertical light tubes hung at uneven heights among thin steel
//! poles over a black mirror of a floor; the camera walks slowly down an
//! aisle through it.
//!  - Shape: each tube's lit length is the spectrum at its place across the
//!    forest (left = bass); a build draws them down, a drop lights them all.
//!  - Motion: the walk runs on the energy clock; a wave of light runs away
//!    from the camera through the rows on every beat (towards it every
//!    other two bars); the camera sways across the aisle with the phrase.

use std::f32::consts::PI;

use super::lit::{self, Lit, Look, h, pulse, scale3, wrap};
use super::mesh::{self, MeshData, V3};
use super::rx::{Rx, follow, repeat};
use super::show::{Frame, Pal, Show};
use super::xf::{Xf, euler};
use crate::showparams::ParamDef;

const NC: usize = 12;
const NR: usize = 13;
const NT: usize = NC * NR;
const DX: f32 = 1.5;
const STEP: f32 = 2.5;
const SPAN: f32 = NR as f32 * STEP;
const Z0: f32 = -6.0;
const METRES_PER_BEAT: f32 = 0.45;
const AISLE: f32 = 1.6;

// Unity builds a floor and never draws it: the "mirror" is the dim
// reflected tubes over the void. Kept so the mesh indices match.
#[allow(dead_code)]
const M_FLOOR: usize = 0;
const M_POLE: usize = 1;
const M_TUBE: usize = 2; // + i
const M_MIRROR: usize = 2 + NT; // + i

const LOOK: Look = Look { classic_a: [0.75, 0.85, 1.0], classic_b: [0.4, 0.6, 1.0], spots: [0.15, 0.65, 0.55] };

pub struct LightForest {
    lit: Lit,
    x: [f32; NT],
    y0: [f32; NT],
    len: [f32; NT],
    has_pole: [bool; NT],
    share: [f32; NT],
    kick: f32,
    swell: f32,
}

impl Default for LightForest {
    fn default() -> Self {
        let mut s = Self {
            lit: Lit::default(),
            x: [0.0; NT],
            y0: [0.0; NT],
            len: [0.0; NT],
            has_pole: [false; NT],
            share: [1.0; NT],
            kick: 0.0,
            swell: 0.0,
        };
        for i in 0..NT {
            let ii = i as i32;
            let c = i % NC;
            let side = if c < NC / 2 { -1.0 } else { 1.0 };
            let k = if c < NC / 2 { NC / 2 - 1 - c } else { c - NC / 2 }; // 0 next to the aisle
            s.x[i] = side * (AISLE + k as f32 * DX + (h(ii, 1) - 0.5) * 0.6);
            // Most stand on the floor.
            s.y0[i] = if h(ii, 6) < 0.6 { 0.05 + h(ii, 2) * 0.4 } else { 0.8 + h(ii, 2) * 2.4 };
            s.len[i] = 1.6 + h(ii, 3) * 3.4;
            s.has_pole[i] = h(ii, 4) < 0.35;
        }
        s
    }
}

impl Show for LightForest {
    fn shader(&self) -> &'static str {
        lit::SHADER
    }

    fn build(&mut self) -> Vec<MeshData> {
        let mut m = vec![
            mesh::rounded_box([60.0, 0.2, 80.0], 0.0, 1),
            mesh::lit_tube(&[[0.0; 3], [0.0, 9.0, 0.0]], 0.035, 8, 8),
        ];
        for i in 0..NT {
            m.push(mesh::lit_tube(&[[0.0; 3], [0.0, self.len[i], 0.0]], 0.03, 16, 10));
        }
        // Each tube's reflection, lit from the floor line down as the tube is lit up.
        for i in 0..NT {
            m.push(mesh::lit_tube(&[[0.0; 3], [0.0, -self.len[i], 0.0]], 0.03, 16, 10));
        }
        self.lit.meshes(m)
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
        let ph = b - b.floor();
        let bar = (b / 4.0).floor() as i32;
        let toward = wrap(bar >> 1, 2) == 1;
        let accent = if repeat(b, 4.0) < 1.0 { 1.0 } else { 0.6 };
        let amp = (0.5 + 0.9 * self.kick + 0.5 * rx.bass_fast) * accent * (1.0 - calm);
        self.swell += dt * (0.1 + 0.08 * rx.lum);
        let off = repeat(self.lit.travel * METRES_PER_BEAT, SPAN);

        let sb = self.lit.shot(b);
        let sway = (b / 64.0 * PI * 2.0).sin();
        let (pos, look): (V3, V3) = match wrap(sb, 3) {
            1 => ([sway * 0.6, 0.45, -3.0], [sway * 0.2, 2.4, 10.0]),
            2 => ([sway * 0.8, 4.2, -4.0], [0.0, 1.6, 14.0]),
            _ => ([sway * 0.7, 1.6, -3.0], [sway * 0.3, 1.9, 12.0]),
        };
        self.lit.camera(out, pos, look, dt, 2.0, 55.0);
        let cp = out.cam.pos;

        let cast = self.lit.knobs.cast;
        let half = AISLE + (NC / 2) as f32 * DX;
        // The nearest tubes in front of the camera become the lights.
        let mut near: Vec<(f32, usize, f32, [f32; 3], f32)> = Vec::with_capacity(NT);
        for i in 0..NT {
            let r = i / NC;
            let z = Z0 + repeat(r as f32 * STEP - off, SPAN);
            let fade = ((Z0 + SPAN - z) / 5.0).clamp(0.0, 1.0) * ((z - Z0) / 1.5).clamp(0.0, 1.0);
            let x01 = ((self.x[i] + half) / (2.0 * half)).clamp(0.0, 1.0);
            let depth = (z - Z0) / SPAN;
            let order = if toward { 1.0 - depth } else { depth };
            let mut wave = pulse(ph, order * 0.55) * amp;
            let drift = 0.5 + 0.5 * ((self.swell - depth * 1.3 + x01 * 0.4) * PI * 2.0).sin();
            wave += (drift * 0.8 - wave) * calm;
            let mut want = 0.2 + 0.8 * (rx.spec_at(0.04 + 0.9 * x01) * 1.5).clamp(0.0, 1.0);
            want += (0.85 - want) * calm;
            want += (0.12 - want) * rx.tension * 0.8;
            want += (1.0 - want) * rx.impact;
            self.share[i] = follow(self.share[i], want, 10.0, 2.5, dt);
            let level = (0.35 + wave) * gain * (1.0 + rx.impact * 0.8) * 2.2 * fade;
            let col = if h(i as i32, 5) < 0.7 { self.lit.col_a } else { self.lit.col_b };
            let p = [self.x[i], self.y0[i], z];
            let pole = [self.x[i] + 0.09, 0.0, z];
            if self.has_pole[i] {
                Lit::draw(out, M_POLE, Xf::t(pole), lit::STEEL);
            }
            Lit::draw_emit(out, M_TUBE + i, Xf::t(p), lit::NEON, Lit::emit(col, level, self.share[i]));
            Lit::draw_emit(out, M_MIRROR + i, Xf::t([self.x[i], -self.y0[i], z]), lit::NEON, Lit::emit(col, level * 0.18, self.share[i]));
            if self.has_pole[i] {
                Lit::draw(out, M_POLE, Xf::trs(pole, euler(180.0, 0.0, 0.0), [1.0; 3]), lit::STEEL);
            }
            let mut d = z - cp[2];
            if d < -1.0 || level < 0.01 {
                continue;
            }
            d += (self.x[i] - cp[0]).abs() * 0.6;
            near.push((d, i, level, col, z));
        }
        // Unity keeps the first 32 it meets and swaps in nearer ones; the
        // 32 nearest is what that settles on.
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        for &(_, i, level, col, z) in near.iter().take(32) {
            let a = [self.x[i], self.y0[i], z];
            let top = [a[0], a[1] + self.len[i] * self.share[i].max(0.05), a[2]];
            self.lit.light(a, top, scale3(col, level * cast * 0.5), 0.04);
        }
        self.lit.finish(out, rx, pal, 14.0, 0.003, 0.02, 0.7);
    }
}
