//! Projection on a fixed pleated set. Share the actual ridge endpoints
//! with the projector so the shadows agree even at the scalloped edges.
use super::{
    mesh::{MeshData, V3, Vertex, cross, mul, norm, plane},
    rx::Rx,
    show::{Cam, Draw, Frame, Pal, Show},
};
use std::f32::consts::{PI, TAU};

pub struct FoldTheatre;

const FANS: usize = 3;
const PLEATS: usize = 12;
const COUNT: usize = FANS * PLEATS;
const THROAT: f32 = 0.21;
const RIDGE_Z: f32 = -0.82;

// Each fan starts and ends on a mountain fold. The small gap between
// fans lets a little of the light from the recess through.
fn rim(fan: usize, edge: usize) -> V3 {
    let t = edge as f32 / (2 * PLEATS) as f32;
    let angle = PI * 0.5 + TAU * (fan as f32 + (t - 0.5) * 0.974) / FANS as f32;
    let ridge = edge % 2 == 0;
    let r = 5.18 + 1.95 * (PI * t).sin() - if ridge { 0. } else { 0.26 };
    [1.46 * r * angle.cos(), r * angle.sin(), if ridge { RIDGE_Z } else { 0.72 }]
}

fn folds() -> MeshData {
    let mut mesh = MeshData::default();
    for i in 0..COUNT {
        for side in 0..2 {
            let edge = 2 * (i % PLEATS) + side;
            let a = rim(i / PLEATS, edge);
            let b = rim(i / PLEATS, edge + 1);
            // Duplicate vertices at the creases to preserve flat normals.
            let n = norm(cross(b, a));
            let base = mesh.verts.len() as u32;
            // The integer part selects a pleat, the fraction is 0..0.8
            // so both edges still belong to it after interpolation.
            let x = i as f32 + 0.4 * side as f32;
            for (p, u, r) in [(a, x, THROAT), (b, x + 0.4, THROAT), (b, x + 0.4, 1.), (a, x, 1.)] {
                mesh.verts.push(Vertex { pos: mul(p, r), n, uv: [u, r] });
            }
            mesh.idx.extend([0u32, 1, 2, 0, 2, 3].map(|j| base + j));
        }
    }
    mesh
}

impl Show for FoldTheatre {
    fn shader(&self) -> &'static str {
        "fold_theatre.wgsl"
    }

    fn build(&mut self) -> Vec<MeshData> {
        vec![folds(), plane(64., 40.)]
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, _dt: f32, out: &mut Frame) {
        let t = rx.clk_bass * TAU / 64.;
        let pan = (rx.clk * TAU / 32.).sin();
        out.cam = Cam { pos: [2.6 * t.sin(), 0.75 * t.cos(), -19.5 + 0.65 * pan], look: [0., 0.24, 0.], fov: 44. };
        // The projector swings out far enough to cast a shadow over the
        // valley. Only the pattern opens on a kick, never the paper.
        out.g[0] = [1.9 * t.sin(), 1.35 * (2. * t).cos(), -1., rx.kick];
        out.g[1] = [rx.bass_fast, rx.impact, pan, rx.calm];
        out.g[2] = [THROAT, RIDGE_Z, 0., 0.];
        for (i, hue) in [0.25, 0.56, 0.83].into_iter().enumerate() {
            let [r, g, b] = pal.hue(hue + 0.06 * pan);
            out.g[3 + i] = [r * r, g * g, b * b, 1.];
        }
        for i in 0..COUNT {
            let j = i % PLEATS;
            let a = rim(i / PLEATS, j * 2);
            let b = rim(i / PLEATS, j * 2 + 2);
            out.g[8 + i] = [a[0], a[1], b[0], b[1]];
            // Mirror the spectrum about the high point of each fan.
            let x = (2. * (j as f32 + 0.5) / PLEATS as f32 - 1.).abs();
            out.g[44 + i] = [rx.spec_at(x), (a[1] * 0.13 + a[0] * 0.32).sin(), 0., 0.];
        }
        out.draws.push(Draw::at(0, [0.; 3], [0.; 4]));
        out.draws.push(Draw::at(1, [0., 0., 3.], [1., 0., 0., 0.]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native3d::mesh::{len, sub};

    #[test]
    fn projector_tracks_the_fixed_paper_at_full_kick() {
        let mut show = FoldTheatre;
        let mesh = folds();
        assert_eq!(mesh.idx.len(), COUNT * 12);
        assert!(mesh.outward_share() > 0.999);
        let pal = Pal(vec![[1.; 3]; 8]);
        let mut frame = Frame::default();
        let mut rx = Rx::default();
        for k in 0..=32 {
            rx.clk = k as f32;
            rx.clk_bass = 2. * rx.clk;
            rx.kick = (k % 2) as f32;
            frame.begin();
            show.frame(&rx, &pal, 1. / 60., &mut frame);
            assert_eq!(frame.g[0][3], rx.kick);
            for (i, pleat) in mesh.verts.chunks_exact(8).enumerate() {
                let a = pleat[3].pos;
                let b = pleat[6].pos;
                assert_eq!(frame.g[8 + i], [a[0], a[1], b[0], b[1]]);
                for v in pleat {
                    assert!(v.n[2] < 0. && len(sub(v.pos, frame.cam.pos)) > 17.);
                    assert_eq!(v.uv[0] as usize, i);
                }
            }
        }
    }
}
