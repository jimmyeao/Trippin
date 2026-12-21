//! Six kinetic installations on the same wet sound stage. Coordinates in metres.
//! The rig is permanent. Music moves the suspended objects and the active
//! portions of the light strips, never the structure or the camera directly.
use super::{
    mesh::{self, MeshData, V3, add, cross, len, lerp3, mul, norm, sub},
    rx::Rx,
    show::{Cam, Draw, Frame, Geometry, Pal, Show},
    xf::{I3, Xf, euler, look_rotation, m3_apply, m3_mul},
};
use std::f32::consts::TAU;

pub(super) enum Hall {
    Induction,
    Mass,
    Tide,
    Vault,
    Quarry,
    Blades,
}
const BOX: usize = 0;
const BALL: usize = 1;
const PIPE: usize = 2;
const RING: usize = 3;
const BULB: usize = 4;
const ROCK: usize = 5;
// Material IDs shared with hall.wgsl. Positive values are the lamp power.
const WALL: f32 = -1.;
const METAL: f32 = -2.;
const SCREEN: f32 = -3.;
const BASALT: f32 = -4.;
const INK: f32 = -5.;

// The native palette already includes album-art fades. Sample away from
// the dark and white end stops. Keep lamp power independent of how dark
// the cover is, and ease very dark samples towards neutral white.
fn lamp(pal: &Pal, at: f32) -> V3 {
    let c = pal.at(at);
    let peak = c[0].max(c[1]).max(c[2]);
    c.map(|x| ((x + 0.025) / (peak + 0.025)).powf(2.2))
}

fn shard() -> MeshData {
    // A cleaved mineral with hard normals and two skew fracture planes.
    let belt = [
        [0.95, 0.2, 0.],
        [0.3, -0.35, 1.],
        [-0.54, 0.3, 0.7],
        [-1., -0.1, -0.25],
        [0.1, 0.1, -0.8],
    ];
    let mut m = MeshData::default();
    for i in 0..belt.len() {
        for tip in [[0.2, 1., 0.18], [-0.32, -1., -0.24]] {
            let a = belt[i];
            let b = belt[(i + 1) % belt.len()];
            let sign = -tip[1];
            let n = mul(norm(cross(sub(a, tip), sub(b, tip))), sign);
            for pos in if sign > 0. { [tip, a, b] } else { [tip, b, a] } {
                m.idx.push(m.verts.len() as u32);
                m.verts.push(mesh::Vertex {
                    pos,
                    n,
                    uv: [0.; 2],
                });
            }
        }
    }
    m
}
impl Show for Hall {
    fn geometry(&self) -> Geometry {
        Geometry::Instanced
    }
    fn shader(&self) -> &'static str {
        "hall.wgsl"
    }
    fn build(&mut self) -> Vec<MeshData> {
        vec![
            mesh::rounded_box([1.; 3], 0.028, 1),
            mesh::sphere(1., 36, 24),
            mesh::tube(&[[0., 0., -0.5], [0., 0., 0.5]], &[1.; 2], 8),
            mesh::tube(&mesh::circle(1., 160, 0.), &[0.012; 161], 10),
            mesh::sphere(1., 6, 4),
            shard(),
        ]
    }
    fn frame(&mut self, rx: &Rx, pal: &Pal, _dt: f32, o: &mut Frame) {
        let t = TAU * (rx.clk % 32.) / 32.;
        let b = TAU * (rx.clk_bass % 16.) / 16.;
        let m = TAU * (rx.clk_mh % 16.) / 16.;
        let backlit = matches!(self, Hall::Quarry | Hall::Mass);
        let deep = matches!(self, Hall::Blades | Hall::Vault);
        let tide = matches!(self, Hall::Tide);
        let wide = o.aspect.min(1.);
        let extra = (1. - wide) * if matches!(self, Hall::Mass) { 34. } else { 14. };
        let (x, y, z, aim) = match self {
            Hall::Induction => (
                5.5 * t.sin(),
                2.2 + 0.9 * t.cos(),
                -19.2 + 1.6 * t.cos(),
                3.23,
            ),
            Hall::Mass => (
                4. * t.sin(),
                2. + 0.75 * b.cos(),
                -20. + 1.65 * t.cos(),
                3.35,
            ),
            Hall::Tide => (
                4.5 * t.sin(),
                1.65 + 0.8 * t.sin(),
                -15. + 2.3 * t.cos(),
                2.9,
            ),
            Hall::Vault => (
                2.65 * t.sin(),
                1.4 + 0.7 * t.cos(),
                -16. + 3.1 * t.sin(),
                2.7,
            ),
            Hall::Quarry => (
                4. * t.cos(),
                1.7 + 0.8 * t.sin(),
                -19.8 + 1.5 * t.cos(),
                3.18,
            ),
            Hall::Blades => (
                3.5 * t.sin(),
                2. + 1.1 * t.cos(),
                -15. + 2.5 * t.cos(),
                2.95,
            ),
        };
        o.cam = Cam {
            pos: [x * wide, y, z - extra],
            look: [-0.15 * x * wide, aim, if deep { 5. } else { 0. }],
            fov: 43.,
        };
        let key = lamp(pal, 0.32);
        let accent = lamp(pal, 0.72);
        o.g[0] = [t, b, m, if backlit { 1. } else { 0. }];
        o.g[1] = [key[0], key[1], key[2], 0.];
        o.g[2] = [accent[0], accent[1], accent[2], 0.];
        let mut s = Stage {
            o,
            rx,
            t,
            b,
            m,
            key,
            accent,
            light: accent,
        };
        s.room(backlit, deep, tide);
        match self {
            Hall::Induction => s.induction(),
            Hall::Mass => s.mass(),
            Hall::Tide => s.tide(),
            Hall::Vault => s.vault(),
            Hall::Quarry => s.quarry(),
            Hall::Blades => s.blades(),
        }
        o.mirror_floor(0., 110., if backlit { 0.55 } else { 0.85 });
        // The mirror pass carries the actual lamp colours. Keep the diffuse
        // slab neutral even when a saturated palette is on air.
        o.floor.as_mut().unwrap().concrete = [0.64, 0.64, 0.64, if backlit { 0.19 } else { 0.085 }];
    }
}
struct Stage<'a> {
    o: &'a mut Frame,
    rx: &'a Rx,
    t: f32,
    b: f32,
    m: f32,
    key: V3,
    accent: V3,
    light: V3,
}
impl Stage<'_> {
    fn part(&mut self, mesh: usize, xf: Xf, mat: f32) {
        self.o.draws.push(Draw {
            mesh,
            xf,
            p: [mat, 0., 0., 0.],
            e: if mat > 0. {
                [self.light[0], self.light[1], self.light[2], 1.]
            } else {
                [0.; 4]
            },
            add: false,
        });
    }
    fn block(&mut self, p: V3, size: V3, mat: f32) {
        self.part(BOX, Xf::trs(p, I3, size), mat);
    }
    fn rod(&mut self, a: V3, b: V3, r: f32, mat: f32) {
        let v = sub(b, a);
        self.part(
            PIPE,
            Xf::trs(
                mul(add(a, b), 0.5),
                look_rotation(v, [1., 0., 0.]),
                [r, r, len(v)],
            ),
            mat,
        );
    }
    fn haze(&mut self, p: V3, size: f32, gain: f32) {
        self.o.glow(p, size, [0.62 * gain; 3]);
    }
    fn halo(&mut self, p: V3, size: f32, gain: f32) {
        self.o.glow(p, size, mul(self.light, gain));
    }
    fn room(&mut self, backlit: bool, deep: bool, tide: bool) {
        let end = if deep { 55. } else { 20. };
        self.block([0., 7., end], [36., 14., 0.5], WALL);
        self.block([0., 14.1, 11.], [36., 0.2, 92.], WALL);
        for side in [-1., 1.] {
            let x = side * 16.;
            self.block([x, 7., 11.], [0.4, 14., 92.], WALL);
            for i in 0..if deep { 12 } else { 6 } {
                let z = -14. + i as f32 * 6.;
                self.block([x * 0.96, 7., z], [0.85, 14., 0.8], METAL);
                self.block([x * 0.96, 0.62, z], [1.3, 1.24, 1.3], METAL);
                self.block([x * 0.93, 6.8, z], [0.05, 13.6, 0.14], INK);
                self.block([x * 0.93, 1.4, z], [0.055, 0.06, 0.28], 0.8);
                self.block([x * 0.48, 13.4, z], [15.4, 0.65, 0.48], METAL);
            }
        }
        if backlit {
            self.block([0., 6.2, 9.4], [22.6, 12.4, 0.7], METAL);
            self.block([0., 6.2, 9.], [22., 11.9, 0.12], SCREEN);
            for side in [-1., 1.] {
                self.haze([side * 10., 5., 8.], 20., 0.28);
                for i in 0..3 {
                    self.block(
                        [side * (11.6 + i as f32 * 0.42), 7., 8.],
                        [0.12, 14., 0.22],
                        INK,
                    );
                }
            }
        }
        if !tide && !deep {
            for i in 0..2 {
                let z = if i == 0 { -1.8 } else { 2.8 };
                self.block([0., 9.56, z], [14., 0.34, 0.6], METAL);
                for side in [-1., 1.] {
                    self.block([4. * side, 11.8, z], [0.12, 4.5, 0.12], INK);
                    self.block(
                        [3.7 * side, 9.35, z],
                        [4.4, 0.095, 0.18],
                        if backlit { 0.55 } else { 2.6 },
                    );
                    self.haze([3.7 * side, 9.16, z], 6., 0.16);
                    let cable = mesh::catenary(
                        [side * 4., 9.48, z - 0.35],
                        [side * 6.8, 9.48, z - 0.35],
                        0.65,
                        12,
                    );
                    for w in cable.windows(2) {
                        self.rod(w[0], w[1], 0.022, INK);
                    }
                }
            }
            for (h, w, d, mat) in [
                (0.17, 6., 3.5, INK),
                (0.33, 5.65, 3.25, METAL),
                (0.46, 5.4, 3., INK),
            ] {
                self.block([0., h, 0.], [w, 0.24, d], mat);
            }
            self.block([0., 0.46, -1.52], [3.6, 0.025, 0.04], 1.1);
            for i in -9..=9 {
                self.block([i as f32 * 0.25, 0.6, 0.], [0.17, 0.07, 2.75], METAL);
            }
        }
    }
    fn induction(&mut self) {
        let centre = [0., 4.51, 0.];
        for i in 0..7 {
            let u = i as f32 / 6.;
            self.light = lerp3(self.key, self.accent, u);
            let r = 3.67 - 2.61 * u;
            let yaw =
                68. * (self.b - u * 2.8).sin() + 28. * self.t.sin() + 30. * u * self.rx.bass_fast;
            let pitch = (19. + 21. * self.rx.kick) * (self.m + u * 4.).sin();
            let rot = euler(pitch, yaw, 0.);
            self.part(RING, Xf::trs(centre, rot, [r * 1.015; 3]), INK);
            for side in [-1., 1.] {
                let p = add(centre, m3_apply(&rot, [0., 0., r * 0.012 * side]));
                self.part(RING, Xf::trs(p, rot, [r, r, r * 0.85]), 2.8 + u);
            }
            for j in 0..8 {
                let a = j as f32 * TAU / 8.;
                let p = add(centre, m3_apply(&rot, [r * a.sin(), r * a.cos(), 0.]));
                self.halo(p, r * 0.85, 0.11);
            }
        }
        self.haze(centre, 16., 0.23);
        self.block([0., 0.74, 0.], [0.92, 0.25, 1.], METAL);
    }
    fn mass(&mut self) {
        for j in 0..3 {
            let z = (j as f32 - 1.) * 2.2;
            self.block([0., 9.44, z], [14., 0.2, 0.17], INK);
            for i in -6..=6 {
                let x = i as f32 * 1.05;
                let phase = self.b * 2. + x * 0.51 * self.t.cos();
                let angle =
                    (0.57 + 0.12 * self.rx.bass_slow + 0.05 * self.rx.bass_fast) * phase.sin();
                let anchor = [x, 9.4, z];
                let v = [0.24 * angle.sin() * self.t.sin(), -angle.cos(), angle.sin()];
                let p = add(
                    anchor,
                    mul(norm(v), 6.15 + 0.59 * z + 0.18 * (0.52 * x).cos()),
                );
                self.rod(anchor, p, 0.016, INK);
                self.part(BALL, Xf::trs(p, I3, [0.46; 3]), METAL);
                let up = mul(norm(v), -1.);
                self.rod(add(p, mul(up, 0.43)), add(p, mul(up, 0.53)), 0.085, INK);
            }
        }
    }
    fn tide(&mut self) {
        for j in 0..36 {
            self.light = lerp3(self.key, self.accent, j as f32 / 35.);
            let z = j as f32 * 0.65 - 6.;
            for i in -20..=20 {
                let x = i as f32 * 0.65;
                let wave = (0.44 * x * self.t.cos() + z * 0.55 - self.b * 2.).sin();
                let r = (x * x + z * z).sqrt();
                let cross = (r * 0.84 - self.m * 2.).sin();
                let y = 5.25
                    + wave * (1.2 + 0.7 * self.rx.bass_fast)
                    + cross * (0.6 + 0.55 * self.rx.mid_fast);
                let p = [x, y, z];
                self.rod(p, [x, 14., z], 0.005, WALL);
                let size = 0.038 + 0.023 * self.rx.spec_at((i + 20) as f32 / 40.) + 0.013 * cross;
                self.part(BULB, Xf::trs(p, I3, [size; 3]), 2.85 + wave);
                self.halo(p, 1.15, 0.07 + 0.032 * wave);
            }
        }
    }
    fn vault(&mut self) {
        for i in 0..19 {
            let z = -5. + i as f32 * 3.;
            let u = i as f32 / 18.;
            self.light = lerp3(self.key, self.accent, u);
            let chase = 0.5 + 0.5 * (3. * self.b - 16. * u + 2. * self.t.sin()).cos();
            let lit = (0.09 + 0.83 * chase.powi(2) + 0.14 * self.rx.spec_at(u)).min(1.);
            for side in [-1., 1.] {
                let x = 4.8 * side;
                self.block([x, 4.5, z], [0.36, 9., 0.49], METAL);
                self.block([x, 0.48, z], [0.66, 0.96, 0.84], INK);
                self.block([2.4 * side, 8.9, z], [4.8, 0.38, 0.49], INK);
                self.block([x * 0.98, 4.42, z - 0.27], [0.088, 8.48, 0.055], 0.165);
                let h = 8.48 * lit;
                let y = if i % 2 == 0 {
                    8.66 - h * 0.5
                } else {
                    0.18 + h * 0.5
                };
                self.block([x * 0.98, y, z - 0.31], [0.088, h, 0.055], 3.4);
                self.block(
                    [x * 0.49, 8.68, z - 0.29],
                    [4.76, 0.082, 0.07],
                    0.2 + 2.85 * chase,
                );
                self.halo([x * 0.98, y, z - 0.52], 5., 0.19 * lit);
                self.block([side * 2., 0.125, z], [0.35, 0.25, 2.98], METAL);
                self.block([side * 2., 0.28, z], [0.064, 0.04, 2.85], 0.4 + chase * 2.);
            }
        }
    }
    fn quarry(&mut self) {
        // A slowly precessing fault. Each splinter belongs to one of two
        // plates, with the fine debris travelling furthest as they separate.
        let rot = euler(
            28. * self.m.sin(),
            self.b.to_degrees(),
            36. + 24. * self.t.cos(),
        );
        let p = [1.65 * self.t.sin(), 4.55 + 0.38 * self.b.cos(), 0.];
        let split =
            0.22 + 0.52 * self.rx.bass_fast + 0.38 * self.rx.kick + 0.33 * (1. + self.m.cos());
        for i in 0..470 {
            let u = i as f32 / 470.;
            let a = i as f32 * 2.399963;
            let y = 1. - 2. * u;
            let r = (1. - y * y).sqrt();
            let v = [r * a.cos(), y, r * a.sin()];
            let grit = (a * 4.31).sin() * 0.5 + 0.5;
            let dust = i % 4 == 0;
            let size = if dust {
                0.034 + 0.14 * grit
            } else {
                0.34 + 0.49 * grit
            };
            let mut q = mul(
                v,
                if dust {
                    1.68 + 1.24 * grit + split * 0.24
                } else {
                    1.36 + 0.4 * grit
                },
            );
            q[0] = q[0] * 0.82 + q[0].signum() * split * 0.75;
            q[1] *= 1.12;
            let orientation = m3_mul(&rot, &euler(a * 37., grit * 360., a * 26.));
            self.part(
                ROCK,
                Xf::trs(
                    add(p, m3_apply(&rot, q)),
                    orientation,
                    [0.69 * size, size * 1.65, size],
                ),
                BASALT,
            );
        }
        for sign in [-1., 1.] {
            let centre = add(p, m3_apply(&rot, [sign * (split * 0.75 + 0.85), 0., 0.]));
            self.part(ROCK, Xf::trs(centre, rot, [1.34, 2.48, 1.96]), BASALT);
            self.halo(add(p, m3_apply(&rot, [0., sign * 0.35, 0.])), 4., 0.94);
        }
        self.haze([0., 0.94, 0.], 5., 0.41);
    }
    fn blades(&mut self) {
        for j in 0..12 {
            let z = -5. + j as f32 * 2.;
            let u = j as f32 / 11.;
            self.light = lerp3(self.key, self.accent, u);
            for i in -4..=4 {
                if i == 0 {
                    continue;
                }
                let x = i as f32 * 2.42;
                let side = x.signum();
                let wave = (self.m * 2. - u * 7. + 0.25 * x.abs()).sin();
                let angle = side * (0.13 * self.t.sin() + (0.28 + 0.19 * self.rx.bass_fast) * wave);
                let axis = [angle.sin(), angle.cos(), 0.];
                let p = [x, 0.66, z];
                self.block([x, 0.23, z], [0.86, 0.46, 0.84], INK);
                self.rod([x, 0.62, z - 0.34], [x, 0.62, z + 0.34], 0.29, METAL);
                self.rod(p, add(p, mul(axis, 7.6)), 0.094, METAL);
                let foot = add(p, [0., 0., -0.087]);
                let on = 0.37
                    + 0.25 * (1. + (self.b * 3. - u * 9. + x * 0.34).cos())
                    + 0.13 * self.rx.spec_at(u);
                self.rod(
                    add(foot, mul(axis, 0.14)),
                    add(foot, mul(axis, 7.6 * on)),
                    0.055,
                    3.4,
                );
                self.halo(add(foot, mul(axis, 3.85 * on)), 3.7, 0.095);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::native3d::show::{MAX_INSTANCES, by_name};
    #[test]
    fn palette_changes_emitters_but_keeps_the_stage_neutral() {
        let mut o = Frame::default();
        let mut scene = Hall::Induction;
        for channel in 0..3 {
            let mut colour = [0.; 3];
            colour[channel] = 0.65;
            o.begin();
            scene.frame(&Rx::default(), &Pal(vec![colour; 8]), 0., &mut o);
            let floor = o.floor.unwrap().concrete;
            assert_eq!(floor[0], floor[1]);
            assert_eq!(floor[0], floor[2]);
            assert!(o.draws.iter().any(|d| d.p[0] > 0.));
            for d in &o.draws {
                if d.p[0] > 0. {
                    assert!(d.e[channel] > 0.99);
                    assert!(d.e[(channel + 1) % 3] < 0.01);
                } else {
                    assert_eq!(d.e, [0.; 4]);
                }
            }
        }
        assert_eq!(lamp(&Pal(vec![[0.; 3]; 8]), 0.32), [1.; 3]);
    }

    #[test]
    fn installations_have_continuous_travel_and_reactive_geometry() {
        for id in [
            "induction_hall",
            "suspended_mass",
            "light_tide",
            "parallax_vault",
            "black_quarry",
            "blade_field",
        ] {
            let mut show = by_name(id).unwrap();
            let meshes = show.build();
            for aspect in [16. / 9., 9. / 16.] {
                let mut o = Frame {
                    aspect,
                    ..Default::default()
                };
                let mut rest = Vec::new();
                for (time, level) in [(0., 0.), (0., 1.), (5., 0.), (4096., 0.)] {
                    let mut rx = Rx::default();
                    rx.clk = time;
                    rx.clk_bass = time;
                    rx.clk_mh = time;
                    rx.bass_fast = level;
                    rx.mid_fast = level;
                    rx.kick = level;
                    rx.spec = [level; 32];
                    o.begin();
                    show.frame(&rx, &Pal(vec![]), 1. / 60., &mut o);
                    assert_eq!(o.floor.unwrap().draws, o.draws.len());
                    assert!(o.draws.len() <= MAX_INSTANCES);
                    assert!(o.draws.iter().all(|d| d.mesh < meshes.len()));
                    let pose: Vec<_> = o
                        .draws
                        .iter()
                        .flat_map(|d| d.xf.rows().into_iter().flatten())
                        .collect();
                    assert!(pose.iter().all(|v| v.is_finite()));
                    if rest.is_empty() {
                        rest = pose;
                    } else {
                        assert_eq!(rest.len(), pose.len());
                        let change = rest
                            .iter()
                            .zip(pose)
                            .map(|(x, y)| (x - y).abs())
                            .fold(0., f32::max);
                        if time == 4096. {
                            assert!(change < 0.005, "{id} wrap {change}");
                        } else {
                            assert!(change > 0.01, "{id} time {time} level {level}");
                        }
                    }
                }
            }
        }
    }
}
