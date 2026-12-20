//! Reed Engine. Each brass tongue is clamped at the rail. The shader
//! bends its centreline through an arc, keeping the material length.
use super::{
    mesh::{self, MeshData},
    rx::Rx,
    show::{Cam, Draw, Frame, Pal, Show},
};
use std::f32::consts::{PI, TAU};

pub struct ReedEngine;
const COUNT: usize = 32;
const PITCH: f32 = 0.56;
const FOOT: f32 = 0.92;

fn tongue() -> MeshData {
    // A flattened capsule. Duplicate the seam so the cylindrical
    // parameter doesn't interpolate across the front face.
    let mut m = mesh::grid(16, 40);
    for v in &mut m.verts {
        let (s, c) = (TAU * (v.uv[0] + 1. / 32.)).sin_cos();
        v.pos = [0.157 * c.signum() + 0.057 * c, v.uv[1], 0.057 * s];
        v.n = [c, 0., s];
    }
    // The free ends turn towards the eye on a hard stroke. Give
    // their cut faces a separate normal for the narrow brass glint.
    let tip = m.verts.len() as u32;
    for i in 0..16 {
        let mut v = m.verts[40 * 17 + i];
        v.n = [0., 1., 0.];
        m.verts.push(v);
    }
    for i in 1..15 {
        m.idx.extend_from_slice(&[tip, tip + i, tip + i + 1]);
    }
    m.orient()
}

impl Show for ReedEngine {
    fn shader(&self) -> &'static str {
        "reed_engine.wgsl"
    }

    fn build(&mut self) -> Vec<MeshData> {
        vec![
            tongue(),
            mesh::rounded_box([19., 0.94, 2.1], 0.14, 4),
            mesh::rounded_box([0.48, 0.44, 0.56], 0.064, 3),
            mesh::quad_up(70., 64.),
            mesh::plane(80., 42.),
            mesh::rounded_box([18.3, 0.065, 0.08], 0.028, 3),
        ]
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, _dt: f32, out: &mut Frame) {
        let sweep = (TAU * rx.clk_high / 128.).sin();
        let drift = TAU * rx.clk / 64.;
        out.cam = Cam { pos: [4.1 * drift.sin(), 8.8 + 0.7 * drift.cos(), -17.8], look: [0., 3.54, -0.55], fov: 39. };
        let pick = 8.8 * sweep;
        out.g[0][0] = pick;
        out.draws.push(Draw::at(1, [0., 0.5, 0.], [1.; 4]));
        out.draws.push(Draw::at(3, [0.; 3], [2.; 4]));
        out.draws.push(Draw::at(4, [0., 6., 8.], [3.; 4]));
        out.draws.push(Draw::at(5, [0., 0.49, -1.045], [4.; 4]));
        let rail = pal.hue(0.57);
        out.g[1] = [rail[0] * rail[0], rail[1] * rail[1], rail[2] * rail[2], 1.];
        for i in 0..COUNT {
            let s = i as f32 / (COUNT - 1) as f32;
            let x = (i as f32 - 0.5 * (COUNT - 1) as f32) * PITCH;
            let amp = rx.spec_at(s);
            let touch = (-1.8 * (x - pick).powi(2)).exp();
            let length = 4.15 + 3.42 * (PI * s).sin();
            // A broad bass stroke, with the smaller travelling pluck
            // and individual spectrum readings superimposed.
            let bend = 0.13 + 0.52 * amp + 0.32 * touch + rx.kick * (0.66 + 0.19 * (x + drift).cos());
            let c = pal.hue(0.26 + 0.58 * s + 0.05 * drift.sin());
            let mut d = Draw::at(0, [x, FOOT, 0.], [0., length, bend, amp]);
            d.e = [c[0] * c[0], c[1] * c[1], c[2] * c[2], touch];
            out.draws.push(d);
            out.draws.push(Draw::at(2, [x, FOOT, 0.], [1.; 4]));
        }
        out.glow([pick, 0.49, -1.16], 1.4, rail);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stroke_leaves_the_clamps_fixed_and_the_tips_clear() {
        let mut show = ReedEngine;
        let reed = tongue();
        assert!(reed.outward_share() > 0.999);
        assert!(reed.verts.iter().all(|v| v.pos[0].abs() < 0.5 * PITCH));
        let mut rx = Rx::default();
        let mut frame = Frame::default();
        let pal = Pal(vec![[1.; 3]; 8]);
        rx.spec.fill(1.);
        for j in 0..=32 {
            rx.kick = j as f32 / 32.;
            rx.clk = j as f32 * 2.;
            rx.clk_high = j as f32 * 4.;
            frame.begin();
            show.frame(&rx, &pal, 1. / 60., &mut frame);
            assert_eq!(frame.draws.len(), 4 + 2 * COUNT);
            for pair in frame.draws[4..].chunks_exact(2) {
                assert_eq!(pair[0].xf.point([0.; 3]), pair[1].xf.point([0.; 3]));
                let [_, length, bend, _] = pair[0].p;
                assert!(bend > 0. && bend < 1.83);
                assert!(length * bend.sin() / bend > 2.);
                assert!(frame.cam.pos[2].abs() - length > 9.);
            }
        }
    }
}
