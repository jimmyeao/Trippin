//! A relief table. Each key slides in its own sleeve, so even the
//! sharpest crest has to leave the hexagonal tiling intact.
use super::{
    gear,
    mesh::{self, MeshData},
    rx::Rx,
    show::{Cam, Draw, Frame, Geometry, Pal, Show},
};
use std::f32::consts::TAU;

pub struct PinAtlas;

const COLS: usize = 41;
const ROWS: usize = 23;
const PITCH: f32 = 0.46;
const RADIUS: f32 = 0.25;
const TRAVEL: f32 = 5.4;

fn pin() -> MeshData {
    let mut m = gear::lathe(&[
        [0., 0.], [0.211, 0.], [RADIUS, -0.038],
        [RADIUS, -0.124], [0.224, -0.147], [0.224, -TRAVEL],
    ], 6);
    // Turn a flat towards the neighbour along x. Preserve the bevel's
    // normal as well as its position.
    for v in &mut m.verts {
        for a in [&mut v.pos, &mut v.n] {
            *a = [-a[2], a[1], a[0]];
        }
    }
    m
}

impl Show for PinAtlas {
    fn geometry(&self) -> Geometry {
        Geometry::Instanced
    }

    fn shader(&self) -> &'static str {
        "pin_atlas.wgsl"
    }

    fn build(&mut self) -> Vec<MeshData> {
        vec![pin(), mesh::rounded_box([19.88, 0.57, 9.93], 0.2, 3), mesh::quad_up(100., 100.)]
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, _dt: f32, out: &mut Frame) {
        let t = TAU * rx.clk / 32.;
        let swing = (TAU * rx.clk_bass / 64.).sin();
        let roll = TAU * rx.clk_mh / 16.;
        out.cam = Cam {
            pos: [3.4 * t.sin(), 15. + 1.6 * t.cos(), -18.4],
            look: [0., 0.93, 0.],
            fov: 38.,
        };
        out.g[0] = [t, swing, roll, 0.];
        out.draws.push(Draw::at(1, [0., -0.285, 0.], [1.; 4]));
        out.draws.push(Draw::at(2, [0., -0.58, 0.], [2.; 4]));
        for j in 0..ROWS {
            let z = (j as f32 - 11.) * PITCH * 0.8660254;
            for i in 0..COLS {
                let x = (i as f32 - 20. + 0.5 * (j % 2) as f32 - 0.25) * PITCH;
                let band = (x.abs() / 9.4).min(1.);
                let note = rx.spec_at(band);
                // The spectrum is a mountain chain, tallest along a
                // moving fault. A kick sends a second ridge out from it.
                let spine = 1.29 * (0.54 * x + roll).sin() + 0.11 * x * swing;
                let offset = z - spine;
                let ridge = (-0.32 * offset * offset).exp();
                let r = ((x - 2. * swing).powi(2) * 0.43 + z * z).sqrt();
                let wave = 0.5 + 0.5 * (1.72 * r - 2. * t).cos();
                let front = r - 1.2 - 2.7 * rx.kick;
                let crest = (-0.86 * front * front).exp();
                let lift = 0.27 + ridge * (0.59 + 1.34 * note)
                    + wave * (0.34 + 0.64 * rx.bass_fast)
                    + rx.kick * (0.37 + 1.48 * crest);
                let [r, g, b] = pal.hue(0.17 + 0.4 * ridge + 0.24 * wave + 0.06 * swing);
                let mut d = Draw::at(0, [x, lift, z], [0., lift, ridge, wave]);
                d.e = [r * r, g * g, b * b, note];
                out.draws.push(d);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relief_keeps_every_pin_in_its_socket() {
        let m = pin();
        assert!(m.outward_share() > 0.999);
        assert!(m.verts.iter().all(|v| v.pos[0].abs() < PITCH * 0.5));
        let mut show = PinAtlas;
        let mut out = Frame::default();
        let mut rx = Rx::default();
        let pal = Pal(vec![[1.; 3]; 8]);
        rx.spec.fill(1.);
        rx.bass_fast = 1.;
        for k in 0..=16 {
            rx.kick = k as f32 / 16.;
            rx.clk = k as f32 * 2.;
            rx.clk_bass = rx.clk;
            rx.clk_mh = rx.clk;
            out.begin();
            show.frame(&rx, &pal, 0., &mut out);
            assert_eq!(out.draws.len(), COLS * ROWS + 2);
            let cam = out.cam;
            let m = crate::native3d::pass::view_proj(cam.pos, cam.look, cam.fov, 16. / 9.);
            let check_frame = |x: f32, y: f32, z: f32| {
                let clip = |i: usize| x * m[0][i] + y * m[1][i] + z * m[2][i] + m[3][i];
                assert!(clip(0).abs().max(clip(1).abs()) < 0.98 * clip(3));
            };
            for x in [-9.94, 9.94] {
                for z in [-4.965, 4.965] {
                    check_frame(x, -0.57, z);
                    check_frame(x, 0., z);
                }
            }
            for d in &out.draws[2..] {
                let [x, y, z] = d.xf.point([0.; 3]);
                check_frame(x, y, z);
                assert!(x.abs() + RADIUS < 9.94 && z.abs() + RADIUS < 4.965);
                assert!(y > 0.147 && y < TRAVEL);
                assert!(mesh::len(mesh::sub(out.cam.pos, [x, y, z])) > 12.);
            }
        }
    }
}
