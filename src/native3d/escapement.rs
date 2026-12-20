//! Macro watch movement. The train runs on the smooth clock, independently
//! of the recoil of the balance. All shafts point down +Z into the plate.
use super::{
    gear,
    mesh::{self, MeshData, V3},
    rx::Rx,
    show::{Cam, Draw, Frame, Geometry, Pal, Show},
    xf::{Xf, euler},
};
use std::f32::consts::{PI, TAU};

pub struct Escapement;
const PITCH: f32 = 0.075;
const TRAIN: [(usize, f32); 3] = [(48, 0.), (32, 0.23), (32, PI + 0.19)];

fn radial(r: f32, a: f32, z: f32) -> Xf {
    Xf::tr([r * a.cos(), r * a.sin(), z], euler(0., 0., a.to_degrees()))
}

fn place(mut m: MeshData, xf: Xf) -> MeshData {
    for v in &mut m.verts {
        v.pos = xf.point(v.pos);
        v.n = super::xf::m3_apply(&xf.m, v.n);
    }
    m
}

// Closed annular section with cut edges on both shoulders. z=0 is the face.
fn ring(r: f32, w: f32, depth: f32, bevel: f32, sides: usize) -> MeshData {
    let i = r - w;
    let b = bevel;
    let m = gear::lathe(
        &[
            [i, -b],
            [i + b, 0.],
            [r - b, 0.],
            [r, -b],
            [r, b - depth],
            [r - b, -depth],
            [i + b, -depth],
            [i, b - depth],
            [i, -b],
        ],
        sides,
    );
    place(m, Xf::tr([0.; 3], euler(-90., 0., 0.)))
}

fn wheel(teeth: usize, spokes: usize) -> MeshData {
    let r = teeth as f32 * PITCH;
    let mut parts = vec![ring(r - 0.088, 0.29, 0.23, 0.034, teeth * 4), ring(0.61, 0.44, 0.25, 0.045, 72)];
    for j in 0..teeth {
        let mut tooth = mesh::rounded_box([0.21, 0.22, 0.215], 0.027, 2);
        for v in &mut tooth.verts {
            v.pos[1] *= 0.88 - 1.08 * v.pos[0];
            v.n[0] += 1.08 * v.n[1] * v.pos[1];
            v.n = mesh::norm(v.n);
        }
        parts.push(place(tooth, radial(r - 0.034, TAU * j as f32 / teeth as f32, 0.115)));
    }
    for j in 0..spokes {
        let arm = mesh::rounded_box([r - 0.85, 0.26, 0.18], 0.045, 3);
        parts.push(place(arm, radial(0.5 * r + 0.08, TAU * j as f32 / spokes as f32, 0.12)));
    }
    MeshData::combine(parts)
}

fn balance() -> MeshData {
    let mut parts = vec![ring(3.47, 0.43, 0.32, 0.046, 192), ring(0.59, 0.36, 0.3, 0.04, 72)];
    for j in 0..3 {
        let a = TAU * j as f32 / 3.;
        for side in [-1., 1.] {
            let mut spoke = mesh::rounded_box([2.7, 0.146, 0.22], 0.04, 3);
            // Splayed forks. Transform normals by the inverse transpose
            // of the bend, so a strip light follows the sweep of each edge.
            for v in &mut spoke.verts {
                let x = v.pos[0] + 1.35;
                v.pos[1] += side * (0.086 + 0.115 * x * x);
                v.n[0] -= side * 0.23 * x * v.n[1];
                v.n = mesh::norm(v.n);
            }
            parts.push(place(spoke, radial(1.78, a, 0.14)));
        }
    }
    MeshData::combine(parts)
}

fn pins() -> MeshData {
    let mut parts = vec![];
    for j in 0..12 {
        let a = TAU * j as f32 / 12.;
        parts.push(place(ring(0.148, 0.136, 0.115, 0.024, 32), radial(3.245, a, -0.095)));
    }
    MeshData::combine(parts)
}

fn spring() -> MeshData {
    let points: Vec<V3> = (0..=864)
        .map(|j| {
            let u = j as f32 / 864.;
            let r = 0.42 + 2.56 * u;
            let a = TAU * 9. * u;
            [r * a.cos(), r * a.sin(), 0.]
        })
        .collect();
    mesh::tube(&points, &vec![0.044; points.len()], 8)
}

// Opposing teeth meet gaps. A 32-beat revolution is continuous through
// the 4096-beat wrap, including the faster 3:2 wheels.
fn train(i: usize, phase: f32) -> Xf {
    let (teeth, a) = TRAIN[i];
    let mut xf = radial(if i == 0 { 0. } else { (TRAIN[0].0 + teeth) as f32 * PITCH }, a, 0.77);
    let ratio = TRAIN[0].0 as f32 / teeth as f32;
    let angle = if i == 0 { phase } else { a + ratio * (a - phase) + PI / teeth as f32 };
    xf.m = euler(0., 0., angle.to_degrees());
    xf
}

fn camera(t: f32, aspect: f32) -> Cam {
    // Aim a little towards the near wheel to compensate for perspective.
    // In portrait keep the whole balance and let the outer train run off screen.
    let fov = 2. * (0.333 / aspect.clamp(0.45, 1.)).atan().to_degrees();
    let lead = (1.05 * t.sin() - 0.25) * ((aspect - 1.) * 1.4).clamp(0., 1.);
    Cam { pos: [4.8 * t.sin(), -6.2 + 2.7 * t.cos(), -14.8], look: [lead, 0., -0.32], fov }
}

impl Show for Escapement {
    fn geometry(&self) -> Geometry {
        Geometry::Instanced
    }
    fn shader(&self) -> &'static str {
        "escapement.wgsl"
    }
    fn build(&mut self) -> Vec<MeshData> {
        vec![
            mesh::plane(64., 48.),
            wheel(48, 8),
            wheel(32, 6),
            balance(),
            pins(),
            spring(),
            ring(3.99, 0.36, 0.38, 0.036, 192),
            ring(0.47, 0.19, 0.25, 0.045, 72),
            mesh::sphere(0.31, 40, 24),
            ring(0.35, 0.33, 1.06, 0.042, 64),
            ring(3.258, 0.037, 0.035, 0.008, 192),
            // Fixed stud under the moving rim, joining the last coil to the case.
            mesh::rounded_box([0.78, 0.14, 0.16], 0.03, 3),
            ring(2.92, 0.36, 0.51, 0.052, 128),
            ring(0.84, 0.53, 0.53, 0.062, 64),
            ring(0.114, 0.112, 0.082, 0.016, 24),
            ring(0.35, 0.33, 2.46, 0.042, 64),
        ]
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, _dt: f32, out: &mut Frame) {
        let t = TAU * rx.clk / 32.;
        let swing = (TAU * rx.clk_mh / 64.).sin();
        let recoil = 0.18 * swing + 0.68 * rx.kick + 0.13 * rx.bass_fast;
        out.cam = camera(t, out.aspect);
        out.g[0] = [t, recoil, swing, rx.kick];
        for (i, hue) in [0.24, 0.54, 0.86].into_iter().enumerate() {
            let [r, g, b] = pal.hue(hue);
            out.g[i + 1] = [r * r, g * g, b * b, 1.];
        }
        for j in 0..32 {
            out.g[4 + j][0] = rx.spec_at(j as f32 / 31.);
        }
        let mut draw =
            |mesh, xf, kind, r| out.draws.push(Draw { mesh, xf, add: false, p: [kind, r, 0., 0.], e: [0.; 4] });
        draw(0, Xf::t([0., 0., 1.65]), 0., 0.);
        for i in 0..TRAIN.len() {
            let shaft = train(i, t);
            draw(if i == 0 { 1 } else { 2 }, shaft, 1., TRAIN[i].0 as f32 * PITCH);
            let phase = shaft.m[1][0].atan2(shaft.m[0][0]);
            out.g[36 + i] = [shaft.t[0], shaft.t[1], TRAIN[i].0 as f32 * PITCH, phase];
        }
        draw(3, radial(0., recoil, -0.83), 2., 0.);
        draw(4, radial(0., recoil, -0.83), 3., 0.);
        draw(5, Xf::t([0., 0., -0.25]), 4., 0.);
        draw(6, Xf::t([0., 0., -0.64]), 5., 0.);
        draw(10, radial(0., recoil, -0.847), 8., 0.);
        draw(11, Xf::t([3.33, 0., -0.28]), 2., 0.);
        for i in 0..TRAIN.len() {
            let [x, y, _] = train(i, t).t;
            let z = if i == 0 { -1.02 } else { 0.45 };
            draw(7, Xf::t([x, y, z]), 6., 0.);
            draw(8, Xf::t([x, y, z + 0.14]), 7., 0.);
            draw(if i == 0 { 15 } else { 9 }, Xf::t([x, y, z + 0.26]), 3., 0.);
            draw(13, Xf::t([x, y, 1.13]), 9., 0.);
            if i != 0 {
                draw(12, Xf::t([x, y, 1.15]), 9., 0.);
                for j in 0..6 {
                    let a = TAU * j as f32 / 6.;
                    let center = [x + 2.74 * a.cos(), y + 2.74 * a.sin(), 1.08];
                    draw(14, Xf::tr(center, euler(0., 0., 37. * j as f32)), 10., 0.);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bezel_and_landscape_bearings_clear_the_frame_throughout_the_orbit() {
        for aspect in [16. / 9., 9. / 16.] {
            for j in 0..128 {
                let t = TAU * j as f32 / 128.;
                let c = camera(t, aspect);
                let m = super::super::pass::view_proj(c.pos, c.look, c.fov, aspect);
                for i in 0..if aspect > 1. { 3 } else { 1 } {
                    let [x, y, _] = train(i, t).t;
                    let (r, z) = if i == 0 { (3.99, -0.64) } else { (2.92, 1.08) };
                    for k in 0..64 {
                        let (s, c) = (TAU * k as f32 / 64.).sin_cos();
                        let clip = |a: usize| m[0][a] * (x + r * c) + m[1][a] * (y + r * s) + m[2][a] * z + m[3][a];
                        assert!(clip(0).abs().max(clip(1).abs()) < 0.96 * clip(3));
                    }
                }
            }
        }
    }

    #[test]
    fn wheel_pitch_and_tooth_phase_stay_matched() {
        for i in 1..TRAIN.len() {
            let (n, a) = TRAIN[i];
            for j in 0..128 {
                let t = TAU * j as f32 / 128.;
                let xf = train(i, t);
                let rot = xf.m[1][0].atan2(xf.m[0][0]);
                let phase = (a - t) * 48. + (a + PI - rot) * n as f32;
                assert!((phase.cos() + 1.).abs() < 0.0001);
                assert!((xf.t[0].hypot(xf.t[1]) - PITCH * (48 + n) as f32).abs() < 0.001);
            }
        }
        for m in Escapement.build() {
            assert!(m.outward_share() > 0.999);
        }
    }
}
