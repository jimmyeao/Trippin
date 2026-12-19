//! gimbal_rings_3d: `unity_gimbal_rings` (GimbalRingsShow.cs) natively. Four
//! nested chrome rings, a gyroscope hung in the dark over a black mirror
//! floor; a neon strip round the inside of each ring and one soft bar
//! overhead are the only lights, so the chrome shows the other rings' neon.
//!  - Shape: each ring's neon draws round its circle with its band (outer =
//!    bass .. inner = highs) and the ring swells with it and the kick.
//!  - Motion: the rings turn on their nested axes on the energy clock, the
//!    spin reversing over each 8 bars; a wave of light runs through them on
//!    every beat (outer in, out again every two bars).

use std::f32::consts::PI;

use super::lit::{self, Lit, Look, pulse, scale3, wrap};
use super::mesh::{self, MeshData, V3};
use super::rx::{Rx, follow, repeat};
use super::show::{Frame, Pal, Show};
use super::xf::{I3, M3, Xf, euler, m3_mul};
use crate::showparams::ParamDef;

const N: usize = 4;
const RADIUS: [f32; N] = [2.2, 1.72, 1.26, 0.82];
/// Degrees per beat.
const RATE: [f32; N] = [9.0, -14.0, 19.0, -26.0];

const M_FLOOR: usize = 0;
const M_RING: usize = 1; // + k
const M_NEON: usize = 1 + N; // + k

const LOOK: Look = Look { classic_a: [0.25, 0.85, 1.0], classic_b: [0.8, 0.95, 1.0], spots: [0.15, 0.65, 0.45] };

fn axis(k: usize, a: f32) -> M3 {
    if k % 2 == 0 { euler(0.0, a, 0.0) } else { euler(a, 0.0, 0.0) }
}

pub struct GimbalRings {
    lit: Lit,
    ang: [f32; N],
    share: [f32; N],
    swell_k: [f32; N],
    last_travel: Option<f32>,
    kick: f32,
    swell: f32,
}

impl Default for GimbalRings {
    fn default() -> Self {
        Self { lit: Lit::default(), ang: [0.0; N], share: [1.0; N], swell_k: [0.0; N], last_travel: None, kick: 0.0, swell: 0.0 }
    }
}

impl Show for GimbalRings {
    fn shader(&self) -> &'static str {
        lit::SHADER
    }

    fn build(&mut self) -> Vec<MeshData> {
        let mut m = vec![mesh::rounded_box([60.0, 0.2, 60.0], 0.0, 1)];
        for r in RADIUS {
            m.push(mesh::lit_tube(&mesh::circle(r, 160, 90.0), 0.07, 160, 16));
        }
        for r in RADIUS {
            m.push(mesh::lit_tube(&mesh::circle(r - 0.08, 160, 90.0), 0.022, 160, 10));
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
        self.last_travel = None;
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        let dt = dt.clamp(1e-4, 1.0 / 20.0);
        self.lit.tick(rx, pal, &LOOK, dt, out);
        let (b, calm) = (rx.beat_s, rx.calm);
        self.kick = rx.kick; // already a hit envelope (rx.rs): no second follow
        let gain = rx.gain(0.75, 1.3) * self.lit.knobs.glow;
        let travel = self.lit.travel;
        let mut dtr = self.last_travel.map_or(0.0, |l| travel - l);
        if dtr < 0.0 {
            dtr += 4096.0;
        }
        self.last_travel = Some(travel);
        let swing = (b / 32.0 * PI).sin();
        let ph = b - b.floor();
        let bar = (b / 4.0).floor() as i32;
        let outward = wrap(bar >> 1, 2) == 1;
        let accent = if repeat(b, 4.0) < 1.0 { 1.0 } else { 0.6 };
        let amp = (0.5 + 0.9 * self.kick + 0.5 * rx.bass_fast) * accent * (1.0 - calm);
        self.swell += dt * (0.12 + 0.08 * rx.lum);
        let band = [rx.bass_fast, rx.mid_fast, rx.mh_fast, rx.high_fast];
        let cast = self.lit.knobs.cast;

        Lit::draw(out, M_FLOOR, Xf::t([0.0, -2.9, 0.0]), lit::BLACK);
        let mut q = I3;
        for k in 0..N {
            self.ang[k] = repeat(self.ang[k] + dtr * RATE[k] * swing, 360.0);
            q = m3_mul(&q, &axis(k, self.ang[k]));
            self.swell_k[k] = follow(self.swell_k[k], 0.08 * (band[k] * 1.2).clamp(0.0, 1.0) + 0.05 * self.kick, 14.0, 3.5, dt);
            let sc = 1.0 + self.swell_k[k];
            let m = Xf::trs([0.0; 3], q, [sc, sc, sc]);

            let order = if outward { (N - 1 - k) as f32 / (N - 1) as f32 } else { k as f32 / (N - 1) as f32 };
            let mut wave = pulse(ph, order * 0.5) * amp;
            let drift = 0.5 + 0.5 * ((self.swell - k as f32 * 0.18) * PI * 2.0).sin();
            wave += (drift * 0.8 - wave) * calm;
            let mut want = 0.3 + 0.7 * (band[k] * 1.3).clamp(0.0, 1.0);
            want += (1.0 - want) * calm;
            want += (0.12 - want) * rx.tension * 0.8;
            want += (1.0 - want) * rx.impact;
            self.share[k] = follow(self.share[k], want, 10.0, 2.5, dt);
            let level = (0.3 + wave) * gain * (1.0 + rx.impact * 0.8) * 2.6;
            let col = if k % 2 == 0 { self.lit.col_a } else { self.lit.col_b };

            Lit::draw(out, M_RING + k, m, lit::CHROME);
            Lit::draw_emit(out, M_NEON + k, m, lit::NEON, Lit::emit(col, level, self.share[k]));
            // The lit arc as 7 chords of line light.
            let r = RADIUS[k] - 0.08;
            const C: usize = 7;
            let lc = scale3(col, level * cast * 0.5 / C as f32 * 3.0);
            for j in 0..C {
                let a0 = (90.0 - 360.0 * self.share[k] * j as f32 / C as f32).to_radians();
                let a1 = (90.0 - 360.0 * self.share[k] * (j + 1) as f32 / C as f32).to_radians();
                let p0 = m.point([a0.cos() * r, a0.sin() * r, 0.0]);
                let p1 = m.point([a1.cos() * r, a1.sin() * r, 0.0]);
                self.lit.light(p0, p1, lc, 0.03);
            }
        }
        // One soft bar high overhead, so the chrome keeps its form.
        self.lit.light([-3.0, 6.0, 1.5], [3.0, 6.0, 1.5], scale3([0.5, 0.52, 0.55], 0.6 + 0.4 * calm), 0.4);
        self.lit.finish(out, rx, pal, 40.0, 0.002, 0.02, 0.5);

        let sb = self.lit.shot(b);
        let th = (travel * 1.4).to_radians();
        let (rad, y, look): (f32, f32, V3) = match wrap(sb, 3) {
            1 => (4.6, 0.4, [0.0; 3]),
            2 => (6.2, -1.9, [0.0, 0.4, 0.0]),
            _ => (7.2, 0.9, [0.0; 3]),
        };
        let pos = [th.sin() * rad, y, -th.cos() * rad];
        self.lit.camera(out, pos, look, dt, 2.0, 45.0);
    }
}
