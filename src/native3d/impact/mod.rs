//! The Impact shows share instanced materials, clocks and lighting.
//! Meshes are built once. The two large particle fields use low-poly
//! instances, leaving the curved meshes for the foreground subjects.
use super::{
    mesh::{self, MeshData, V3, Vertex, add, cross, len, mul, norm, sub},
    rx::{Rx, follow},
    show::{Cam, Draw, Frame, Geometry, Pal, Show},
    stage::BeamStyle,
    xf::{I3, Xf, euler, look_rotation},
};
use std::f32::consts::{PI, TAU};

mod arena;
mod craft;
mod curves;
mod drive;
mod fields;
mod machines;
mod relics;
mod sculpture;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, PartialEq)]
#[repr(u8)]
pub(super) enum Scene {
    Engine,
    Face,
    Reactor,
    Shards,
    Cathedral,
    Serpent,
    Cube,
    Rain,
    Gravity = 9, // Preserve the shader ID used by running builds.
    Scarab,
    Owl,
    Harp,
    Crown,
    Shell,
    Jet,
    Vinyl,
    Pistons,
    Rails,
    Iris,
    Fan,
    Panorama,
    Ballroom,
    Scissor,
    Summit,
    Fold,
    Heart,
    Cable,
    Time,
    Spines,
}
impl Scene {
    pub fn show(self) -> Box<dyn Show> {
        Box::new(Impact {
            scene: self,
            drop: 0.,
            waves: [-1.; 4],
        })
    }
}
struct Impact {
    scene: Scene,
    drop: f32,
    waves: [f32; 4],
}

const PLANE: usize = 0;
const BLOCK: usize = 1;
const BALL: usize = 2;
const RING: usize = 3;
const PIPE: usize = 4;
const BEAD: usize = 5;
const SPECIAL: usize = 6;

// Matches the material selectors in impact.wgsl.
const SKY: f32 = 0.;
const STEEL: f32 = 1.;
const BRASS: f32 = 2.;
const DARK: f32 = 3.;
const LIGHT: f32 = 4.;
const SUN: f32 = 5.;
const FACE: f32 = 6.;
const GLASS: f32 = 7.;
const TILE: f32 = 8.;
const BASALT: f32 = 9.;
const WATER: f32 = 10.;
const DROP: f32 = 11.;
const LAVA: f32 = 12.;
const DISK: f32 = 13.;
const SCALE: f32 = 14.;
const PLASMA: f32 = 15.;
const HAZE: f32 = 16.;
const ENAMEL: f32 = 17.;
const VINYL: f32 = 18.;
const OPTIC: f32 = 19.;
const ZERO: V3 = [0.; 3];
const STEEL_BLUE: V3 = [0.22, 0.57, 1.];
const AMBER: V3 = [1., 0.29, 0.041];

fn hash(mut n: u32) -> f32 {
    n = n.wrapping_mul(747796405).wrapping_add(2891336453);
    let v = ((n >> ((n >> 28) + 4)) ^ n).wrapping_mul(277803737);
    ((v >> 22) ^ v) as f32 / u32::MAX as f32
}
fn tint(p: &Pal, x: f32) -> V3 {
    let c = p.hue(x);
    c.map(|v| v * v)
}
fn mix(a: V3, b: V3, w: f32) -> V3 {
    add(mul(a, 1. - w), mul(b, w))
}
fn orbit(o: &mut Frame, at: V3, dist: f32, a: f32, tilt: f32) {
    let d = dist / o.aspect.clamp(0.25, 1.);
    o.cam = Cam {
        pos: add(
            at,
            mul([a.sin() * tilt.cos(), tilt.sin(), -a.cos() * tilt.cos()], d),
        ),
        look: at,
        fov: 36.,
    };
}

struct Stage<'a> {
    o: &'a mut Frame,
    rx: &'a Rx,
    t: f32,
    m: f32,
    b: f32,
    k: f32,
    drop: f32,
    a: V3,
    c: V3,
}
impl Stage<'_> {
    fn part(&mut self, mesh: usize, xf: Xf, material: f32, rgb: V3, value: f32) {
        self.o.draws.push(Draw {
            mesh,
            xf,
            p: [material, value, 0., 0.],
            e: [rgb[0], rgb[1], rgb[2], 1.],
            add: material == HAZE,
        });
    }
    fn solid(&mut self, mesh: usize, xf: Xf, mat: f32) {
        self.part(mesh, xf, mat, self.a, 0.);
    }
    fn bar(&mut self, xf: Xf, col: V3) {
        self.part(BLOCK, xf, LIGHT, col, 0.);
    }
    fn sphere(&mut self, p: V3, r: f32, material: f32, col: V3) {
        self.part(BALL, Xf::trs(p, I3, [r; 3]), material, col, 0.);
    }
    fn rod(&mut self, p: V3, q: V3, r: f32, mat: f32, col: V3) {
        let v = sub(q, p);
        self.part(
            PIPE,
            Xf::trs(
                mix(p, q, 0.5),
                look_rotation(v, [0., 1., 0.]),
                [r, r, len(v).max(0.0001)],
            ),
            mat,
            col,
            0.,
        );
    }
    fn light(&mut self, p: V3, power: f32) {
        self.o.g[5] = [p[0], p[1], p[2], power];
    }
    fn arc(&mut self, start: V3, end: V3, seed: f32, col: V3, width: f32) {
        let mut last = start;
        let phase = self.m * 5. + self.b * 2. + seed;
        for j in 1..=24 {
            let x = j as f32 / 24.;
            let a = phase + 27. * x;
            let w = 0.09 * (PI * x).sin() * (0.65 + 0.65 * self.rx.mh_fast);
            let q = add(
                mix(start, end, x),
                mul(
                    [
                        (a + 2. * (x * 36. + phase).sin()).sin(),
                        (2. * a + seed).cos(),
                        a.cos(),
                    ],
                    w,
                ),
            );
            self.o.beam(
                last,
                q,
                width * 0.32,
                col,
                0.98,
                BeamStyle {
                    core: 86.,
                    smoke: 0.18,
                    fade: 1.,
                    hot: 0.34,
                    ..Default::default()
                },
            );
            last = q;
        }
    }
}

impl Show for Impact {
    fn geometry(&self) -> Geometry {
        Geometry::Instanced
    }
    fn shader(&self) -> &'static str {
        "impact.wgsl"
    }
    fn build(&mut self) -> Vec<MeshData> {
        let mut meshes = vec![
            mesh::plane(2., 2.),
            mesh::rounded_box([1.; 3], 0.075, 2),
            mesh::sphere(1., 56, 36),
            mesh::tube(&mesh::circle(1., 128, 0.), &[0.034; 129], 12),
            mesh::tube(&[[0., 0., -0.5], [0., 0., 0.5]], &[1., 1.], 18),
            mesh::sphere(1., 10, 6),
        ];
        match self.scene {
            Scene::Face => meshes.push(sculpture::face()),
            Scene::Shards | Scene::Crown | Scene::Heart => meshes.push(fields::shard()),
            Scene::Cube => meshes.push(mesh::rounded_box([1.; 3], 0.068, 1)),
            Scene::Gravity | Scene::Rain => meshes.push(mesh::sphere(1., 6, 4)),
            Scene::Serpent => meshes.push(sculpture::scale()),
            _ => {}
        }
        meshes
    }
    fn cut_in(&mut self) {
        self.drop = 0.;
        self.waves = [-1.; 4];
    }
    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, o: &mut Frame) {
        self.drop = follow(self.drop, rx.impact, 12., 60., dt);
        for age in &mut self.waves {
            if *age >= 0. {
                *age += dt;
                if *age > 1.8 {
                    *age = -1.;
                }
            }
        }
        if rx.kick_onset {
            self.waves.rotate_right(1);
            self.waves[0] = 0.;
        }
        let t = TAU * rx.clk_bass / 64.;
        let m = TAU * rx.clk_mh / 32.;
        let b = TAU * rx.clk / 32.;
        // Keep a recognisable material temperature through palette changes.
        let warm = tint(pal, 0.08 + 0.06 * t.sin());
        let cool = tint(pal, 0.62 + 0.11 * m.sin());
        let (a, c) = match self.scene {
            Scene::Engine | Scene::Gravity => (mix(AMBER, warm, 0.23), mix(STEEL_BLUE, cool, 0.27)),
            Scene::Scarab => (mix([0., 0.82, 0.69], cool, 0.22), AMBER),
            Scene::Owl => (mix(STEEL_BLUE, cool, 0.28), [1., 0.39, 0.02]),
            Scene::Harp => (mix([1., 0.68, 0.26], warm, 0.45), cool),
            Scene::Crown => (mix([1., 0.018, 0.077], warm, 0.18), AMBER),
            Scene::Shell => (mix([0., 0.79, 0.92], cool, 0.36), [0.24, 0.22, 0.91]),
            Scene::Jet => (mix(STEEL_BLUE, cool, 0.32), AMBER),
            Scene::Vinyl => (warm, cool),
            Scene::Pistons => (mix(AMBER, warm, 0.24), STEEL_BLUE),
            Scene::Rails => (mix([0.31, 0.05, 1.], cool, 0.23), [0.38, 0.76, 1.]),
            Scene::Iris => (mix(STEEL_BLUE, cool, 0.32), warm),
            Scene::Fan => (mix(AMBER, warm, 0.21), mix(STEEL_BLUE, cool, 0.32)),
            Scene::Panorama => (
                mix([1., 0.018, 0.127], warm, 0.23),
                mix(STEEL_BLUE, cool, 0.25),
            ),
            Scene::Ballroom => (
                mix([1., 0.59, 0.23], warm, 0.22),
                mix([0.41, 0.17, 1.], cool, 0.24),
            ),
            Scene::Scissor => (
                mix([0., 1., 0.33], warm, 0.12),
                mix([0.38, 0.025, 1.], cool, 0.22),
            ),
            Scene::Summit => (mix([1., 0.016, 0.014], warm, 0.16), mix(AMBER, cool, 0.25)),
            Scene::Fold => (
                mix([0., 0.81, 1.], cool, 0.38),
                mix([0.62, 0.18, 1.], warm, 0.4),
            ),
            Scene::Heart => (mix([1., 0.006, 0.026], warm, 0.09), AMBER),
            Scene::Cable => (mix([0., 1., 0.65], cool, 0.36), AMBER),
            Scene::Time => (mix([1., 0.63, 0.14], warm, 0.29), STEEL_BLUE),
            Scene::Spines => (
                mix([0., 1., 0.41], cool, 0.24),
                mix([1., 0.025, 0.29], warm, 0.21),
            ),
            Scene::Serpent => (
                mix([0.06, 1., 0.52], warm, 0.14),
                mix([0.02, 0.28, 0.38], cool, 0.18),
            ),
            Scene::Face => (
                mix([1., 0.57, 0.18], warm, 0.18),
                mix(STEEL_BLUE, cool, 0.26),
            ),
            Scene::Cube | Scene::Cathedral => (
                mix([0.035, 0.64, 1.], warm, 0.16),
                mix([0.51, 0.1, 1.], cool, 0.22),
            ),
            Scene::Shards => (
                mix([1., 0.02, 0.08], warm, 0.4),
                mix([0.01, 0.085, 0.33], cool, 0.27),
            ),
            Scene::Reactor => (mix(AMBER, warm, 0.31), mix([0.025, 0.39, 1.], cool, 0.17)),
            Scene::Rain => (warm, mix([0.01, 0.52, 1.], cool, 0.31)),
        };
        o.g[0] = [t, m, rx.kick, rx.bass_fast];
        o.g[1] = [rx.tension, self.drop, rx.mid_fast, rx.high_fast];
        o.g[2] = [self.scene as u8 as f32, o.aspect, b, rx.calm];
        o.g[3] = [a[0], a[1], a[2], 0.];
        o.g[4] = [c[0], c[1], c[2], 0.];
        o.g[5] = [0., 0., 0., 0.];
        o.g[6] = self.waves;
        let mut s = Stage {
            o,
            rx,
            t,
            m,
            b,
            k: rx.kick,
            drop: self.drop,
            a,
            c,
        };
        s.solid(PLANE, Xf::default(), SKY);
        match self.scene {
            Scene::Engine => s.engine(),
            Scene::Reactor => s.reactor(),
            Scene::Cathedral => s.cathedral(),
            Scene::Face => s.liquid(),
            Scene::Serpent => s.serpent(),
            Scene::Shards => s.shards(),
            Scene::Cube => s.cube(),
            Scene::Rain => s.rain(),
            Scene::Scarab => s.solar_scarab(),
            Scene::Owl => s.night_watch(),
            Scene::Harp => s.aeolian_harp(),
            Scene::Crown => s.regal_steel(),
            Scene::Shell => s.pearl_chamber(),
            Scene::Jet => s.jet_intake(),
            Scene::Vinyl => s.needle_drop(),
            Scene::Pistons => s.six_stroke(),
            Scene::Rails => s.arc_rails(),
            Scene::Iris => s.wide_open(),
            Scene::Fan => s.grand_fan(),
            Scene::Panorama => s.panorama(),
            Scene::Ballroom => s.crystal_ballroom(),
            Scene::Scissor => s.scissor_lasers(),
            Scene::Summit => s.summit_array(),
            Scene::Fold => s.endless_fold(),
            Scene::Heart => s.heart_of_fire(),
            Scene::Cable => s.trefoil_cable(),
            Scene::Time => s.borrowed_time(),
            Scene::Spines => s.spine_garden(),
            Scene::Gravity => s.gravity(),
        }
        self.scene.tracking(o, t, b, m);
    }
}
