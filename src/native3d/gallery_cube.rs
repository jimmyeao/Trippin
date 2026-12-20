//! gallery_cube_3d: `unity_gallery_cube` (GalleryCubeShow.cs) natively. A
//! bare concrete gallery, its back wall one big wall of light, a chrome cage
//! of a cube hung over a plinth with polished black spheres rolling inside,
//! a bench in silhouette.
//!  - Shape: the spheres swell with the bass and burst out to the cage on
//!    every kick, gathering again between; a neon bar over the light wall
//!    is a level meter.
//!  - Motion: the cube turns on the energy clock, its tilt swinging round
//!    and back over each 8 bars; the spheres orbit inside it.
//!  - Breakdown: the spheres gather into a slow cluster and the light wall
//!    brightens to a soft haze.

use std::f32::consts::PI;

use super::lit::{self, Lit, Look, h, mix3, pulse, scale3, wrap};
use super::mesh::{self, MeshData, V3, add, mul, norm};
use super::rx::{Rx, follow};
use super::show::{Frame, Pal, Show};
use super::xf::{I3, Xf, angle_axis, euler, m3_apply};
use crate::showparams::ParamDef;

const NS: usize = 20;
const HALF: f32 = 0.85;
const ZC: f32 = 3.5;
const YC: f32 = 2.3;
const WALL_Z: f32 = 8.0;

const M_FLOOR: usize = 0;
const M_WALL: usize = 1;
const M_SIDE: usize = 2;
const M_CEIL: usize = 3;
const M_PLINTH: usize = 4;
const M_SEAT: usize = 5;
const M_LEG: usize = 6;
const M_LIGHT_WALL: usize = 7;
const M_BAR: usize = 8;
const M_SPHERE: usize = 9;
const M_EDGE: usize = 10;

const LOOK: Look = Look { classic_a: [0.55, 0.75, 1.0], classic_b: [0.8, 0.9, 1.0], spots: [0.15, 0.65, 0.4] };

pub struct GalleryCube {
    lit: Lit,
    home: [V3; NS],
    r: [f32; NS],
    kick: f32,
    burst: f32,
    yaw: f32,
    last_travel: Option<f32>,
    bar_share: f32,
    wall_lv: f32,
}

impl Default for GalleryCube {
    fn default() -> Self {
        let mut home = [[0.0; 3]; NS];
        let mut r = [0.0; NS];
        for k in 0..NS {
            let kk = k as i32;
            // Equal-area starting directions leave windows through the cluster.
            let y = (k as f32 + 0.5) * (2.0 / NS as f32) - 1.0;
            let a = k as f32 * 2.399_963;
            let rad = (1.0 - y * y).sqrt();
            home[k] = [rad * a.cos(), y, rad * a.sin()];
            r[k] = 0.096 + h(kk, 5) * 0.047;
        }
        Self { lit: Lit::default(), home, r, kick: 0.0, burst: 0.0, yaw: 0.0, last_travel: None, bar_share: 1.0, wall_lv: 0.0 }
    }
}

impl Show for GalleryCube {
    fn shader(&self) -> &'static str {
        lit::SHADER
    }

    fn build(&mut self) -> Vec<MeshData> {
        let mut m = vec![
            mesh::rounded_box([18.0, 0.2, 18.0], 0.0, 1),
            mesh::rounded_box([18.0, 7.0, 0.3], 0.0, 1),
            mesh::rounded_box([0.3, 7.0, 18.0], 0.0, 1),
            mesh::rounded_box([18.0, 0.3, 18.0], 0.0, 1),
            mesh::rounded_box([3.2, 0.3, 2.2], 0.02, 2),
            mesh::rounded_box([2.2, 0.12, 0.5], 0.04, 3),
            mesh::rounded_box([0.04, 0.42, 0.04], 0.01, 1),
            mesh::quad_up(9.5, 4.6),
            mesh::lit_tube(&[[-3.6, 0.0, 0.0], [3.6, 0.0, 0.0]], 0.025, 64, 10),
            mesh::sphere(1.0, 32, 20),
        ];
        let c: Vec<V3> = (0..8)
            .map(|i| {
                let s = |bit: i32| if i & bit == 0 { -HALF } else { HALF };
                [s(1), s(2), s(4)]
            })
            .collect();
        for i in 0..8 {
            for bit in [1, 2, 4] {
                if i & bit == 0 {
                    m.push(mesh::lit_tube(&[c[i as usize], c[(i | bit) as usize]], 0.03, 8, 12));
                }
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
        self.burst = follow(self.burst, self.kick * (1.0 - calm), 24.0, 4.0, dt);
        let gain = rx.gain(0.75, 1.3) * self.lit.knobs.glow;
        let travel = self.lit.travel;
        let mut dtr = self.last_travel.map_or(0.0, |l| travel - l);
        if dtr < 0.0 {
            dtr += 4096.0;
        }
        self.last_travel = Some(travel);
        let swing = (b / 32.0 * PI).sin();
        self.yaw += dtr * 14.0 * (0.4 + 0.6 * swing);
        let q = euler(28.0 * swing + 20.0, self.yaw, 18.0 * (b / 64.0 * PI * 2.0).sin());
        let cc = [0.0, YC + 0.12 * (b / 16.0 * PI).sin(), ZC];
        let cast = self.lit.knobs.cast;
        let (col_a, col_b) = (self.lit.col_a, self.lit.col_b);

        // The room.
        Lit::draw(out, M_FLOOR, Xf::t([0.0, -0.1, 2.0]), lit::WET);
        Lit::draw(out, M_WALL, Xf::t([0.0, 3.4, WALL_Z + 0.2]), lit::CONCRETE);
        Lit::draw(out, M_SIDE, Xf::t([-6.5, 3.4, 2.0]), lit::CONCRETE);
        Lit::draw(out, M_SIDE, Xf::t([6.5, 3.4, 2.0]), lit::CONCRETE);
        Lit::draw(out, M_CEIL, Xf::t([0.0, 6.9, 2.0]), lit::CONCRETE);
        Lit::draw(out, M_PLINTH, Xf::t([0.0, 0.15, ZC]), lit::CONCRETE);
        // A soft fill from the camera side, so the concrete reads.
        self.lit.light([-4.0, 5.5, -4.0], [4.0, 5.5, -4.0], scale3(col_b, 0.9 * cast), 2.0);
        let bz = 1.2;
        Lit::draw(out, M_SEAT, Xf::t([0.0, 0.48, bz]), lit::BLACK);
        for l in 0..4 {
            let x = if l & 1 == 0 { -0.95 } else { 0.95 };
            let z = bz + if l & 2 == 0 { -0.18 } else { 0.18 };
            Lit::draw(out, M_LEG, Xf::t([x, 0.21, z]), lit::STEEL);
        }

        // The light wall: a slow breathe, a haze in breakdowns.
        let want_wall = (0.9 + 0.25 * rx.lum + 0.35 * calm + 0.4 * rx.impact) * gain;
        self.wall_lv = follow(self.wall_lv, want_wall, 3.0, 1.5, dt);
        let wc = mix3(col_b, [0.15, 0.29, 0.64], 0.64);
        let wall = Xf::trs([0.0, 2.75, WALL_Z - 0.02], euler(-90.0, 0.0, 0.0), [1.0; 3]);
        Lit::draw_emit(out, M_LIGHT_WALL, wall, lit::SCREEN, Lit::emit(wc, self.wall_lv * 0.24, 1.0));
        for k in 0..4 {
            let y = 0.9 + k as f32 * 1.25;
            self.lit.light([-4.5, y, WALL_Z - 0.15], [4.5, y, WALL_Z - 0.15], scale3(wc, self.wall_lv * cast * 2.2), 1.4);
        }
        // The bar over it: a level meter.
        let ph = b - b.floor();
        let want_bar = 0.15 + 0.85 * (rx.spec_at(0.08) * 1.5).clamp(0.0, 1.0);
        self.bar_share = follow(self.bar_share, want_bar + (1.0 - want_bar) * calm, 14.0, 3.0, dt);
        let bar_lv = (0.8 + pulse(ph, 0.0) * 0.8 * (1.0 - calm)) * gain * 2.0;
        Lit::draw_emit(out, M_BAR, Xf::t([0.0, 5.55, WALL_Z - 0.3]), lit::NEON, Lit::emit(col_a, bar_lv, self.bar_share));
        self.lit.light(
            [-3.6, 5.55, WALL_Z - 0.3],
            [-3.6 + 7.2 * self.bar_share, 5.55, WALL_Z - 0.3],
            scale3(col_a, bar_lv * cast * 0.4),
            0.05,
        );
        // A soft top light, so the chrome and spheres keep their form.
        self.lit.light([-1.5, 6.6, ZC - 1.0], [1.5, 6.6, ZC - 1.0], scale3([0.35, 0.37, 0.4], 1.4 + 0.4 * calm), 0.6);
        // A side light across the room: the cube's chrome and the floor catch it.
        self.lit.light([-6.0, 4.5, 0.0], [-6.0, 4.5, 6.0], scale3(col_b, 0.8 * cast), 0.6);
        // A key on the cube from the front, so it isn't only a silhouette.
        self.lit.light([-2.2, 3.6, 0.6], [2.2, 3.6, 0.6], scale3(mix3(col_b, [1.0; 3], 0.5), 1.6 * cast), 0.78);
        self.lit.light([-2.3, 0.9, 2.1], [-2.3, 4.6, 2.1], scale3([0.42, 0.74, 1.0], cast * 2.0), 0.86);
        self.lit.light([2.4, 0.7, 3.1], [2.4, 4.5, 3.1], scale3(col_a, cast * 2.6), 0.95);

        // The cube and its spheres.
        let cm = Xf::tr(cc, q);
        for e in 0..12 {
            Lit::draw(out, M_EDGE + e, cm, lit::STRIP_CHROME);
        }
        // One rotating shell keeps neighbours apart. The eased hit moves
        // it immediately, with a softer second push on the outer arc.
        let orbit = angle_axis(travel * (159.0 * 360.0 / 4096.0), norm([0.3, 1.0, -0.25]));
        for k in 0..NS {
            let dir = m3_apply(&orbit, self.home[k]);
            let radius = 0.46 - 0.065 * calm + 0.29 * self.kick + 0.15 * self.burst;
            let mut p = mul(dir, radius);
            let rr = self.r[k] * (1.0 + 0.12 * rx.bass_fast);
            // Stay inside the cage.
            let lim = HALF - rr - 0.04;
            p = [p[0].clamp(-lim, lim), p[1].clamp(-lim, lim), p[2].clamp(-lim, lim)];
            Lit::draw(out, M_SPHERE, cm.then(&Xf::trs(p, I3, [rr, rr, rr])), lit::STRIP_CHROME);
        }
        self.lit.finish(out, rx, pal, 40.0, 0.035, 0.03, 1.4);

        // Shots: frontal, three-quarter, low and close; a slow drift. The cube
        // fills about half the frame: from further back the gallery wall
        // outshone it (a small dark lump in a cage, a review found).
        let sb = self.lit.shot(b);
        let drift = (travel / 64.0 * PI * 2.0).sin();
        let (pos, look): (V3, V3) = match wrap(sb, 3) {
            1 => ([2.6 + drift * 0.3, 2.7, 0.7], [0.0, YC, ZC]),
            2 => ([-1.4 + drift * 0.5, 0.7, 0.3], [0.0, YC + 0.2, ZC]),
            _ => ([drift * 0.6, 2.1, -0.5], [0.0, YC, ZC]),
        };
        self.lit.camera(out, pos, look, dt, 2.0, 50.0);
        out.cam.pos[2] = out.cam.pos[2].min(0.65);
    }
}
