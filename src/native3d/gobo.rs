//! gobo_3d: three gobo projectors hung over a wet concrete floor in front
//! of a bare wall, throwing patterned beams through drifting smoke; their
//! patterns land on the floor and the wall as real light.
//!  - Shape: each projector's gobo changes on the bar (a different stencil
//!    each, morphing in over half a beat); the beams widen with the eased
//!    kick and bass (the zoom), so the projected pattern breathes.
//!  - Motion: the gobos turn on the energy clock, the spin reversing with
//!    each 8-bar phrase; the heads tilt and pan in slow phrase-length
//!    sweeps, out of step with each other.
//!  - Breakdowns: the beams narrow and slow to one soft break-up pattern.

use std::f32::consts::PI;

use super::lit::{self, Lit, Look, Spot, scale3, smooth01, wrap};
use super::mesh::{self, MeshData, V3, add, mul, norm};
use super::rx::{Rx, follow, repeat};
use super::show::{Frame, Pal, Show};
use super::xf::{Xf, look_rotation};
use crate::showparams::ParamDef;

const N: usize = 3;
const M_FLOOR: usize = 0;
const M_WALL: usize = 1;
const M_BODY: usize = 2;
const M_LENS: usize = 3;
const M_CONE: usize = 4;
const M_TRUSS: usize = 5;

const FLOOR_Y: f32 = 0.0;
const WALL_Z: f32 = 9.0;
/// The stencils in turn (lit.wgsl `gobo`: 1 triangle .. 6 flower).
const GOBOS: [f32; 6] = [1.0, 2.0, 3.0, 5.0, 6.0, 4.0];

const LOOK: Look = Look { classic_a: [1.0, 0.55, 0.15], classic_b: [0.55, 0.75, 1.0], spots: [0.1, 0.6, 0.3] };

pub struct Gobo {
    lit: Lit,
    spin: f32,
    last_travel: Option<f32>,
    kick: f32,
    zoom: [f32; N],
}

impl Default for Gobo {
    fn default() -> Self {
        Self { lit: Lit::default(), spin: 0.0, last_travel: None, kick: 0.0, zoom: [0.0; N] }
    }
}

/// Where projector k hangs.
fn hang(k: usize) -> V3 {
    [(k as f32 - 1.0) * 3.4, 6.2, 1.0]
}

/// Distance along `dir` from `p` to the floor or the wall, whichever is first.
fn throw(p: V3, dir: V3) -> f32 {
    let mut t = 30.0f32;
    if dir[1] < -1e-3 {
        t = t.min((FLOOR_Y - p[1]) / dir[1]);
    }
    if dir[2] > 1e-3 {
        t = t.min((WALL_Z - p[2]) / dir[2]);
    }
    t.max(0.5)
}

impl Show for Gobo {
    fn shader(&self) -> &'static str {
        lit::SHADER
    }

    fn build(&mut self) -> Vec<MeshData> {
        let lens = mesh::tube(&[[0.0, 0.0, 0.0], [0.0, 0.0, 0.04]], &[0.2, 0.2], 32);
        let truss = mesh::tube(&[[-6.0, 0.0, 0.0], [6.0, 0.0, 0.0]], &[0.06, 0.06], 12);
        let m = vec![
            mesh::rounded_box([60.0, 0.2, 60.0], 0.0, 1),
            mesh::rounded_box([40.0, 24.0, 0.4], 0.0, 1),
            mesh::rounded_box([0.42, 0.42, 0.9], 0.06, 3),
            lens,
            mesh::cone(48),
            truss,
        ];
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
        self.kick = follow(self.kick, rx.kick, 16.0, 3.5, dt);
        let gain = rx.gain(0.75, 1.3) * self.lit.knobs.glow;
        let travel = self.lit.travel;
        let mut dtr = self.last_travel.map_or(0.0, |l| travel - l);
        if dtr < 0.0 {
            dtr += 4096.0;
        }
        self.last_travel = Some(travel);
        // Spin reverses with the 8-bar phrase, slower in breakdowns.
        let swing = (b / 32.0 * PI).sin();
        self.spin += dtr * swing * (0.55 - 0.35 * calm);

        let bar = (b / 4.0).floor() as i32;
        let in_bar = repeat(b, 4.0);
        // The new stencil eases in over the bar's first half beat.
        let morph = smooth01(in_bar / 0.5);
        let cast = self.lit.knobs.cast;

        Lit::draw(out, M_FLOOR, Xf::t([0.0, FLOOR_Y - 0.1, 0.0]), lit::WET);
        Lit::draw(out, M_WALL, Xf::t([0.0, 8.0, WALL_Z + 0.2]), lit::CONCRETE);
        Lit::draw(out, M_TRUSS, Xf::t([0.0, 6.75, 1.0]), lit::STEEL);

        for k in 0..N {
            let kf = k as f32;
            // Aim: a slow figure over the floor and up the wall, each head
            // on its own phase; a wider swing as the music builds.
            let reach = 0.6 + 0.4 * rx.energy;
            let pan = (b / 16.0 * PI + kf * 2.1).sin() * 0.55 * reach + (kf - 1.0) * 0.25;
            let tilt = -0.5 + 0.32 * (b / 24.0 * PI + kf * 1.3).sin() * reach;
            let dir = norm([pan.sin() * tilt.cos(), tilt.sin(), pan.cos() * tilt.cos()]);
            let p = hang(k);
            // Zoom: wider on the kick and with the bass, never jumping.
            let want = 0.55 * self.kick + 0.45 * rx.bass_fast;
            self.zoom[k] = follow(self.zoom[k], want * (1.0 - calm), 10.0, 2.5, dt);
            let half = 9.0 + 7.0 * self.zoom[k] - 3.0 * calm;

            let ga = GOBOS[wrap(bar + k as i32 * 2, GOBOS.len() as i32) as usize];
            let gb_prev = GOBOS[wrap(bar - 1 + k as i32 * 2, GOBOS.len() as i32) as usize];
            // Breakdowns settle on the break-up stencil.
            let (g_now, g_old, blend) = if calm > 0.5 { (4.0, 4.0, 0.0) } else { (gb_prev, ga, morph) };
            let col = match k {
                1 => lit::mix3(self.lit.col_b, [1.0; 3], 0.35),
                _ => self.lit.col_a,
            };
            let level = gain * (0.7 + 0.5 * rx.energy + 0.6 * rx.impact) * (1.0 - 0.45 * calm);
            let dir_turn = if k == 1 { -1.0 } else { 1.0 };
            let s = Spot {
                pos: add(p, mul(dir, 0.48)),
                dir,
                half,
                gobo: g_now,
                gobo_b: g_old,
                blend,
                rot: self.spin * dir_turn + kf,
                col: scale3(col, level * 90.0),
            };
            self.lit.spot(s);
            let len = throw(s.pos, dir);
            Lit::beam(out, M_CONE, &Spot { col: scale3(col, level * 1.6), ..s }, len);

            // The fixture: a body hung under the truss, its lens glowing.
            let rot = look_rotation(dir, [0.0, 1.0, 0.0]);
            Lit::draw(out, M_BODY, Xf::tr(p, rot), lit::STEEL);
            let lens_at = add(p, mul(dir, 0.45));
            Lit::draw_emit(out, M_LENS, Xf::tr(lens_at, rot), lit::BULB, Lit::emit(col, level * 3.0, 1.0));
            self.lit.light(lens_at, lens_at, scale3(col, level * cast * 0.5), 0.2);
        }
        // A dim wash from behind the camera so the room keeps its shape.
        self.lit.light([-9.0, 11.0, 2.0], [9.0, 11.0, 2.0], scale3([0.45, 0.5, 0.6], 0.7 + 0.5 * calm), 0.8);
        self.lit.finish(out, rx, pal, 45.0, 0.012, 0.06, 1.0);

        let sb = self.lit.shot(b);
        let th = (travel * 0.6).to_radians();
        let (pos, look): (V3, V3) = match wrap(sb, 3) {
            1 => ([-7.5 + th.sin() * 0.8, 1.6, -3.0], [0.5, 2.6, 5.0]),
            2 => ([th.sin() * 2.0, 0.9, -7.0], [0.0, 3.4, 4.0]),
            _ => ([th.sin() * 1.5, 2.6, -6.5], [0.0, 2.6, 5.0]),
        };
        self.lit.camera(out, pos, look, dt, 1.5, 55.0);
    }
}
