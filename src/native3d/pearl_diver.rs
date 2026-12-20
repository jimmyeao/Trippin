//! A ribbed shell hinged at the narrow end. The two halves are rigid.
//! Only the current through the fans and the hinge respond to the music.
use super::{
    mesh::{self, MeshData, V3, cross, mul, norm, sub},
    rx::Rx,
    show::{Cam, Draw, Frame, Pal, Show},
    xf::{Xf, euler},
};
use std::f32::consts::{PI, TAU};

pub struct PearlDiver;

const HINGE: V3 = [0., 1.62, 2.8];
const PEARL: V3 = [0., 1.87, -1.1];
const RADIUS: f32 = 1.54;

fn surface(u: f32, v: f32, side: f32) -> V3 {
    // Return the last ribs to the common hinge. The old truncated fan
    // left a strip of open water between the halves on either side.
    let wing = 2.0 * u - 1.0;
    let end = wing.powi(8);
    let a = wing * (1.21 + (PI * 0.5 - 1.21) * end);
    let r = 0.02 + 0.98 * v;
    let rib = (19. * TAU * u).cos();
    let l = r * (7.2 - 2.65 * a * a + 0.15 * rib);
    let cup = 1.34 * (PI * r).sin() * (1. - 0.38 * a * a);
    [1.40 * l * a.sin(), side * (1. - end) * (cup + r * (0.12 + 0.12 * rib)), -l * a.cos()]
}

fn valve(side: f32) -> MeshData {
    // Twelve samples per rib. Keep the fluting in the silhouette too.
    let mut inner = mesh::grid(19 * 12, 44);
    for vertex in &mut inner.verts {
        let [u, v] = vertex.uv;
        vertex.pos = surface(u, v, side);
        let du = sub(surface(u + 0.0005, v, side), surface(u - 0.0005, v, side));
        let dv = sub(surface(u, v + 0.0005, side), surface(u, v - 0.0005, side));
        vertex.n = mul(norm(cross(dv, du)), side);
    }
    let mut outer = inner.clone();
    for vertex in &mut outer.verts {
        vertex.n = mul(vertex.n, -1.);
    }
    MeshData::combine(vec![inner.orient(), outer.orient()])
}

impl Show for PearlDiver {
    fn shader(&self) -> &'static str {
        "pearl_diver.wgsl"
    }

    fn build(&mut self) -> Vec<MeshData> {
        vec![
            valve(-1.),
            valve(1.),
            mesh::sphere(RADIUS, 80, 48),
            mesh::quad_up(100., 100.),
            mesh::plane(96., 56.),
            mesh::grid(4, 32),
        ]
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, _dt: f32, out: &mut Frame) {
        let t = rx.clk_mh * TAU / 32.;
        let drift = rx.clk * TAU / 64.;
        let angle = 26. + 10. * rx.bass_fast + 27. * rx.kick + 6. * rx.impact + 4. * rx.calm;
        out.cam = Cam { pos: [2.2 * drift.sin(), 5.15 + 0.28 * drift.cos(), -16.6], look: [0., 3.72, 0.], fov: 34. };
        out.g[0] = [t, drift, RADIUS, 0.];
        out.g[1] = [PEARL[0], PEARL[1], PEARL[2], 1.];
        for (i, hue) in [0.30, 0.76].into_iter().enumerate() {
            let [r, g, b] = pal.hue(hue + 0.08 * drift.sin());
            out.g[2 + i] = [r * r, g * g, b * b, 1.];
        }
        out.draws.push(Draw::at(0, HINGE, [0.; 4]));
        out.draws.push(Draw { xf: Xf::tr(HINGE, euler(angle, 0., 0.)), ..Draw::at(1, HINGE, [0.; 4]) });
        out.draws.push(Draw::at(2, PEARL, [1., 0., 0., 0.]));
        out.draws.push(Draw::at(3, [0.; 3], [2., 0., 0., 0.]));
        out.draws.push(Draw::at(4, [0., 10., 18.], [3., 0., 0., 0.]));
        for side in [-1., 1.] {
            for j in 0..20 {
                let s = j as f32 / 19.;
                let phase = j as f32 * 2.4;
                let root = [side * (4.6 + 6.9 * s), 0., 4.3 + 2.2 * phase.cos()];
                let bend = (0.36 + 1.12 * rx.spec_at(s)) * (t + phase + side).sin();
                out.draws.push(Draw::at(5, root, [4., bend, 4.6 + 2.4 * phase.sin(), phase]));
            }
        }
        // Keep suspended specks behind the near lip, even at the top
        // of their slow orbit. Opaque depth hides them behind the shell.
        for j in 0..72 {
            let a = 2.4 * j as f32;
            let pos = [10. * (a + drift).sin(), 4.7 + 4.4 * (3.7 * a + drift).cos(), 2. + 5. * (a * 5.1).cos()];
            out.glow(pos, 0.075 + 0.034 * a.sin(), [0.36, 0.73, 0.8]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native3d::mesh::len;

    #[test]
    fn valves_clear_pearl_bed_and_camera_through_the_stroke() {
        let mut show = PearlDiver;
        let meshes = show.build();
        for u in [0., 1.] {
            let hinge = surface(u, 1., 1.);
            assert!(hinge[1].hypot(hinge[2]) < 0.0001);
        }
        let mut rx = Rx::default();
        let pal = Pal(vec![[1.; 3]; 8]);
        let mut out = Frame::default();
        for k in 0..=12 {
            rx.kick = k as f32 / 12.;
            rx.bass_fast = rx.kick;
            rx.impact = rx.kick;
            rx.calm = rx.kick;
            rx.clk = 64. * rx.kick;
            out.begin();
            show.frame(&rx, &pal, 1. / 60., &mut out);
            for d in &out.draws[..2] {
                assert_eq!(d.xf.point([0.; 3]), HINGE);
                for v in &meshes[d.mesh].verts {
                    let p = d.xf.point(v.pos);
                    assert!(p[1] > 0. && len(sub(p, PEARL)) > RADIUS);
                    assert!(len(sub(p, out.cam.pos)) > 11.);
                }
            }
        }
    }
}
