//! neon_shapes_3d: four nested neon outlines standing in a dark room over
//! wet concrete, the only light there is. Hexagon, circle, triangle,
//! square, diamond, pentagon: on every bar the outlines flip edge-on one
//! after another, from the inside out, and come round as the next shape.
//!  - Shape: the figure changes on the bar (the flip); the outlines grow on
//!    the beat and shrink back, a ripple running outward, bigger on the
//!    bar's one and with the kick; each outline's neon draws round with
//!    its band (outer = bass .. inner = highs).
//!  - Motion: each outline turns on the energy clock, neighbours opposite
//!    ways, all reversing with each 8-bar phrase.
//!  - Breakdowns: the flips come every two bars and the pulse melts into a
//!    slow breathing.

use std::f32::consts::PI;

use super::lit::{self, Lit, Look, scale3, wrap};
use super::mesh::{self, MeshData, V3};
use super::rx::{Rx, follow, repeat};
use super::show::{Frame, Pal, Show};
use super::xf::{Xf, euler};
use crate::showparams::ParamDef;

const N: usize = 4;
const RADIUS: [f32; N] = [2.3, 1.72, 1.18, 0.66];
/// Sides of each figure in turn (0 = a circle) and its first corner, deg.
const SHAPES: [(usize, f32); 6] = [(6, 90.0), (0, 0.0), (3, 90.0), (4, 45.0), (4, 90.0), (5, 90.0)];
const CENTRE: V3 = [0.0, 2.75, 0.0];
const WALL_Z: f32 = 4.5;

const M_FLOOR: usize = 0;
const M_WALL: usize = 1;
const M_SHAPE: usize = 2; // + shape * N + copy

const LOOK: Look = Look { classic_a: [0.2, 0.95, 1.0], classic_b: [1.0, 0.25, 0.7], spots: [0.25, 0.75, 0.15] };

/// The outline's corners (unit circumradius scaled by r), for its lights.
fn corners(shape: usize, r: f32) -> Vec<V3> {
    let (n, a0) = SHAPES[shape];
    let n = if n == 0 { 8 } else { n };
    let a0 = if SHAPES[shape].0 == 0 { 0.0 } else { a0 };
    (0..=n)
        .map(|k| {
            let a = (a0 + 360.0 * k as f32 / n as f32).to_radians();
            [a.cos() * r, a.sin() * r, 0.0]
        })
        .collect()
}

pub struct NeonShapes {
    lit: Lit,
    ang: [f32; N],
    last_travel: Option<f32>,
    kick: f32,
    pump: [f32; N],
    share: [f32; N],
}

impl Default for NeonShapes {
    fn default() -> Self {
        Self { lit: Lit::default(), ang: [0.0; N], last_travel: None, kick: 0.0, pump: [0.0; N], share: [1.0; N] }
    }
}

/// The liked beat envelope: a quick rise and an easy fall (AGENTS §6).
fn env(ph: f32) -> f32 {
    let ph = ph.rem_euclid(1.0);
    let rise = (ph / 0.07).clamp(0.0, 1.0);
    rise * rise * (3.0 - 2.0 * rise) * (-3.2 * ph).exp()
}

impl Show for NeonShapes {
    fn shader(&self) -> &'static str {
        lit::SHADER
    }

    fn build(&mut self) -> Vec<MeshData> {
        let mut m = vec![mesh::rounded_box([60.0, 0.2, 60.0], 0.0, 1), mesh::rounded_box([40.0, 20.0, 0.4], 0.0, 1)];
        for &(n, a0) in &SHAPES {
            for r in RADIUS {
                let path = if n == 0 { mesh::circle(r, 160, 90.0) } else { mesh::polygon(n, r, a0, r * 0.08) };
                m.push(mesh::lit_tube(&path, 0.045, 200, 12));
            }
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
        let band = [rx.bass_fast, rx.mid_fast, rx.mh_fast, rx.high_fast];
        let cast = self.lit.knobs.cast;
        // A flip per bar (two in breakdowns).
        let span = if calm > 0.5 { 8.0 } else { 4.0 };
        let step = (b / span).floor() as i32;
        let in_step = b - step as f32 * span;
        let ph = b - b.floor();
        let one = if repeat(b, 4.0) < 1.0 { 1.0 } else { 0.55 };

        Lit::draw(out, M_FLOOR, Xf::t([0.0, -0.1, 0.0]), lit::WET);
        Lit::draw(out, M_WALL, Xf::t([0.0, 8.0, WALL_Z + 0.2]), lit::CONCRETE);

        for c in 0..N {
            let rate = 10.0 + 6.0 * c as f32;
            let dir = if c % 2 == 0 { 1.0 } else { -1.0 };
            self.ang[c] = repeat(self.ang[c] + dtr * rate * dir * swing, 360.0);
            // The flip: inner outlines first, half a beat each.
            let start = (N - 1 - c) as f32 * 0.12;
            let f = ((in_step - start) / 0.5).clamp(0.0, 1.0);
            let flip = f * f * (3.0 - 2.0 * f);
            let shape = wrap(if flip < 0.5 { step - 1 } else { step }, SHAPES.len() as i32) as usize;
            let yaw = flip * 180.0;
            // Grow on the beat, rippling outward; melt into a breath in calm.
            let beat = env(ph - c as f32 * 0.06) * one * (0.7 + 0.6 * self.kick);
            let breathe = 0.5 + 0.5 * (b / 8.0 * PI - c as f32 * 0.6).sin();
            let want = beat * (1.0 - calm) * 0.16 + breathe * calm * 0.08;
            self.pump[c] = follow(self.pump[c], want, 30.0, 8.0, dt);
            let s = 1.0 + self.pump[c];
            let rot = euler(0.0, yaw, self.ang[c]);
            let m = Xf::trs(CENTRE, rot, [s, s, s]);

            let mut share = 0.35 + 0.65 * (band[N - 1 - c] * 1.3).clamp(0.0, 1.0);
            share += (1.0 - share) * calm;
            share += (1.0 - share) * rx.impact;
            share += (0.2 - share) * rx.tension * 0.7;
            self.share[c] = follow(self.share[c], share, 10.0, 2.5, dt);
            // Dim while edge-on, so the flip reads as a turn, not a blink.
            let edge = 1.0 - 0.6 * (flip * PI).sin();
            let level = (0.6 + 1.2 * self.pump[c] / 0.16 * (1.0 - calm)) * gain * edge * (1.0 + 0.7 * rx.impact) * 2.0;
            let col = if c % 2 == 0 { self.lit.col_a } else { self.lit.col_b };
            Lit::draw_emit(out, M_SHAPE + shape * N + c, m, lit::NEON, Lit::emit(col, level, self.share[c]));

            // The outline as line lights round its sides.
            let pts = corners(shape, RADIUS[c]);
            let lc = scale3(col, level * cast * 0.6 * 6.0 / (pts.len() - 1) as f32);
            for w in pts.windows(2) {
                self.lit.light(m.point(w[0]), m.point(w[1]), lc, 0.03);
            }
        }
        self.lit.finish(out, rx, pal, 40.0, 0.002, 0.03, 0.8);

        let sb = self.lit.shot(b);
        let th = (travel * 0.7).to_radians();
        let (pos, look): (V3, V3) = match wrap(sb, 3) {
            1 => ([-3.5 + th.sin() * 0.6, 0.7, -6.0], [0.0, 2.4, 0.0]),
            2 => ([th.sin() * 1.2, 4.6, -6.5], [0.0, 2.2, 0.0]),
            _ => ([th.sin() * 1.0, 1.8, -7.8], [0.0, 2.6, 0.0]),
        };
        self.lit.camera(out, pos, look, dt, 1.5, 45.0);
    }
}
