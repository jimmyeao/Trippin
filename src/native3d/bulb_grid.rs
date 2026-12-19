//! bulb_grid_3d: `unity_bulb_grid` (BulbGridShow.cs) natively. A wall of
//! 16 x 9 glass bulbs in steel sockets over a wet floor; the bulbs are the
//! only lights.
//!  - Formations, a new one every 4 bars, morphing in over a beat: rings
//!    rippling out from the centre on each beat (their reach is the kick),
//!    a cross riding over the wall on the energy clock, the spectrum as
//!    columns (bass left), and a checker swapping on the beat.
//!  - Shape: a lit bulb pushes forward out of its socket and swells.
//!  - Breakdown: a slow diagonal swell instead of the formations.

use std::f32::consts::{PI, TAU};

use super::lit::{self, Lit, Look, pulse, scale3, smooth01, wrap};
use super::mesh::{self, MeshData, add};
use super::rx::{Rx, follow};
use super::show::{Frame, Pal, Show};
use super::xf::{I3, Xf};
use crate::showparams::ParamDef;

const COLS: usize = 16;
const ROWS: usize = 9;
const D: f32 = 0.55;
const YC: f32 = 2.4;

const M_BULB: usize = 0;
const M_SOCKET: usize = 1;
const M_PANEL: usize = 2;
const M_FLOOR: usize = 3;

const LOOK: Look = Look { classic_a: [1.0, 0.62, 0.2], classic_b: [0.62, 0.35, 1.0], spots: [0.15, 0.65, 0.15] };

pub struct BulbGrid {
    lit: Lit,
    v: [f32; COLS * ROWS],
    kick: f32,
    swell: f32,
}

impl Default for BulbGrid {
    fn default() -> Self {
        Self { lit: Lit::default(), v: [0.0; COLS * ROWS], kick: 0.0, swell: 0.0 }
    }
}

impl BulbGrid {
    fn formation(&self, rx: &Rx, f: i32, c: usize, r: usize, b: f32, ph: f32) -> f32 {
        let x = c as f32 - (COLS - 1) as f32 * 0.5;
        let y = r as f32 - (ROWS - 1) as f32 * 0.5;
        match f {
            1 => {
                let t = self.lit.travel;
                let px = (t / 16.0 * TAU).sin() * 6.0;
                let py = (t / 11.0 * TAU).sin() * 3.2;
                let a = (-(x - px) * (x - px) / 0.5).exp();
                let bb = (-(y - py) * (y - py) / 0.4).exp();
                a.max(bb) * 0.85 + a * bb * 0.4
            }
            2 => {
                let h = (rx.spec_at(0.04 + 0.92 * c as f32 / (COLS - 1) as f32) * 1.3).clamp(0.0, 1.0) * ROWS as f32;
                smooth01(h - r as f32 + 0.5)
            }
            3 => {
                let beat_n = b.floor() as i64;
                let on = (c as i64 + r as i64 + beat_n) & 1 == 0;
                if on { 0.35 + 0.65 * pulse(ph, 0.0) } else { 0.05 }
            }
            _ => {
                let d = (x * x + y * y * 1.4).sqrt();
                let reach = 7.0 + 4.0 * self.kick;
                let ring = ph * reach;
                (-(d - ring) * (d - ring) / 1.2).exp() * (-ph * 1.2).exp()
            }
        }
    }
}

impl Show for BulbGrid {
    fn shader(&self) -> &'static str {
        lit::SHADER
    }

    fn build(&mut self) -> Vec<MeshData> {
        self.lit.meshes(vec![
            mesh::sphere(0.2, 24, 16),
            mesh::rounded_box([0.2, 0.2, 0.16], 0.03, 3),
            mesh::rounded_box([14.0, 8.0, 0.2], 0.0, 1),
            mesh::rounded_box([30.0, 0.2, 16.0], 0.0, 1),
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
        let ph = b - b.floor();
        self.swell += dt * (0.12 + 0.08 * rx.lum);
        let block = (b / 16.0).floor() as i32;
        let (f, f_prev) = (wrap(block, 4), wrap(block - 1, 4));
        let morph = smooth01(b - block as f32 * 16.0);

        Lit::draw(out, M_PANEL, Xf::t([0.0, YC, 0.3]), lit::PANEL);
        Lit::draw(out, M_FLOOR, Xf::t([0.0, -0.3, -7.0]), lit::WET);
        let mut row_l = [[0.0f32; 3]; ROWS * 2];
        for r in 0..ROWS {
            for c in 0..COLS {
                let i = r * COLS + c;
                let mut v = self.formation(rx, f_prev, c, r, b, ph);
                v += (self.formation(rx, f, c, r, b, ph) - v) * morph;
                let drift = 0.5 + 0.5 * ((self.swell - (c + r) as f32 * 0.06) * TAU).sin();
                v += (drift * 0.7 - v) * calm;
                v += (1.0 - v) * rx.impact * 0.6;
                self.v[i] = follow(self.v[i], v, 24.0, 6.0, dt);
                let e = self.v[i];
                let col = if ((c + r) / 3) % 2 == 0 { self.lit.col_a } else { self.lit.col_b };
                let level = (0.06 + e * 1.1) * gain * 2.4;
                let p = [(c as f32 - (COLS - 1) as f32 * 0.5) * D, YC + (r as f32 - (ROWS - 1) as f32 * 0.5) * D, 0.0];
                Lit::draw(out, M_SOCKET, Xf::t(add(p, [0.0, 0.0, 0.14])), lit::STEEL);
                let bp = add(p, [0.0, 0.0, -0.14 * e]);
                let s = 1.0 + 0.14 * e;
                Lit::draw_emit(out, M_BULB, Xf::trs(bp, I3, [s, s, s]), lit::BULB, Lit::emit(col, level, 1.0));
                let k = r * 2 + if c < COLS / 2 { 0 } else { 1 };
                row_l[k] = add(row_l[k], scale3(col, level));
            }
        }
        let cast = self.lit.knobs.cast;
        for r in 0..ROWS {
            for hh in 0..2 {
                let y = YC + (r as f32 - (ROWS - 1) as f32 * 0.5) * D;
                let half = (COLS - 1) as f32 * 0.5 * D;
                let (x0, x1) = if hh == 0 { (-half, -0.1) } else { (0.1, half) };
                self.lit.light([x0, y, -0.25], [x1, y, -0.25], scale3(row_l[r * 2 + hh], cast * 0.05), 0.25);
            }
        }
        self.lit.finish(out, rx, pal, 30.0, 0.003, 0.02, 0.6);

        // Front-on, a close angle and a low one; a slow drift. (Unity's
        // depth of field on the close shot has no equivalent here.)
        let sb = self.lit.shot(b);
        let dx = 1.2 * (self.lit.travel / 48.0 * PI * 2.0).sin();
        let (pos, look) = match wrap(sb, 3) {
            1 => ([-2.6 + dx * 0.4, YC + 0.5, -2.4], [0.4, YC, 0.0]),
            2 => ([1.4 + dx * 0.5, 0.3, -3.6], [0.0, YC + 0.4, 0.0]),
            _ => ([dx, YC, -6.2], [dx * 0.5, YC, 0.0]),
        };
        self.lit.camera(out, pos, look, dt, 2.0, 50.0);
    }
}
