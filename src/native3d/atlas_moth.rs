//! Four wings on separate hinges. Their markings live in the same
//! coordinates as the wing veins, so a stroke never drags the print.
use super::{
    mesh::{self, MeshData, V3, cross, norm, sub},
    rx::Rx,
    show::{Cam, Draw, Frame, Pal, Show},
    xf::{Xf, euler},
};
use std::f32::consts::{PI, TAU};

pub struct AtlasMoth;

// Each pair of cubics describes one continuous margin, relative to
// the thorax. Sweep from the leading edge round to the abdomen.
fn wing_point(u: f32, v: f32, hind: bool, side: f32) -> V3 {
    let curve = if hind {
        [[4.1, 0.49], [6.37, -0.56], [5.32, -3.27], [3.56, -3.85], [2.28, -4.28], [0.55, -3.06], [0.19, -1.53]]
    } else {
        [[0.15, 1.12], [1.75, 2.78], [7.24, 4.79], [7.69, 3.33], [8.21, 1.64], [4.4, -2.27], [0.48, -1.32]]
    };
    let j = if u < 0.5 { 0 } else { 3 };
    let t = 2. * u - (j / 3) as f32;
    let a = 1. - t;
    let at = |axis: usize| {
        a * a * a * curve[j][axis]
            + 3. * t * a * a * curve[j + 1][axis]
            + 3. * a * t * t * curve[j + 2][axis]
            + t * t * t * curve[j + 3][axis]
    };
    let cells = if hind { 9. } else { 13. };
    let scallop = (TAU * cells * u).cos();
    let r = (0.012 + 0.988 * v) * (1. - 0.014 * scallop);
    [side * r * at(0), r * at(1), -0.36 * (v * PI).sin() + r * (0.039 * scallop + 0.15 * (u * TAU).sin())]
}

fn wing(hind: bool, side: f32) -> MeshData {
    let mut m = mesh::grid(156, 24);
    let point = |u, v| wing_point(u, v, hind, side);
    for vert in &mut m.verts {
        let [u, v] = vert.uv;
        vert.pos = point(u, v);
        let du = sub(point(u + 0.0005, v), point(u - 0.0005, v));
        let dv = sub(point(u, v + 0.0005), point(u, v - 0.0005));
        vert.n = mesh::mul(norm(cross(dv, du)), side);
    }
    // At full fold the tips curl far enough to show the underside.
    // Both sides carry the same scales, so share the vertices.
    let mut m = m.orient();
    let back = m.idx.chunks_exact(3).flat_map(|t| [t[0], t[2], t[1]]).collect::<Vec<_>>();
    m.idx.extend(back);
    m
}

fn body() -> MeshData {
    let mut parts = vec![mesh::tube(
        &[
            [0., -2.31, -0.03],
            [0., -1.65, -0.09],
            [0., -0.25, -0.12],
            [0., 0.57, -0.16],
            [0., 1.07, -0.11],
            [0., 1.35, -0.12],
        ],
        &[0.048, 0.172, 0.25, 0.34, 0.245, 0.10],
        24,
    )];
    for side in [-1., 1.] {
        let mut path = Vec::new();
        let mut radii = Vec::new();
        for i in 0..=24 {
            let t = i as f32 / 24.;
            path.push([side * (0.09 + 0.94 * t * t), 1.16 + 1.92 * t, -0.12 - 0.4 * t]);
            radii.push(0.019 + 0.045 * (PI * t).sin().powi(2));
        }
        parts.push(mesh::tube(&path, &radii, 8));
    }
    MeshData::combine(parts)
}

impl Show for AtlasMoth {
    fn shader(&self) -> &'static str {
        "atlas_moth.wgsl"
    }

    fn build(&mut self) -> Vec<MeshData> {
        vec![wing(false, -1.), wing(false, 1.), wing(true, -1.), wing(true, 1.), body(), mesh::plane(68., 42.)]
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, _dt: f32, out: &mut Frame) {
        let drift = TAU * rx.clk / 64.;
        let t = TAU * rx.clk_mh / 16.;
        out.cam = Cam { pos: [1.72 * drift.sin(), 0.78 * drift.cos(), -17.7], look: [0., 0., 0.32], fov: 33. };
        out.g[0][0] = t;
        for (i, hue) in [0.26, 0.58, 0.84].into_iter().enumerate() {
            let [r, g, b] = pal.hue(hue + 0.06 * drift.sin());
            out.g[1 + i] = [r * r, g * g, b * b, 1.];
        }
        for i in 0..13 {
            out.g[4 + i][0] = rx.spec_at(i as f32 / 12.);
        }
        // The hindwings trail the front pair. Both fold away from the
        // viewer, keeping the tips well beyond the lens throughout.
        let fold = 43. + 4. * t.sin() - 8. * rx.bass_fast - 31. * rx.kick;
        for i in 0..4 {
            let side = if i % 2 == 0 { -1. } else { 1. };
            let (y, z, angle, mode) =
                if i < 2 { (0.53, 0., fold, 0.) } else { (-0.12, 0.4, fold + 6. + 3. * t.cos(), 1.) };
            let root = [0.13 * side, y, z];
            out.draws.push(Draw {
                xf: Xf::tr(root, euler(0., -side * angle, side * 2.1 * drift.sin())),
                ..Draw::at(i, root, [mode, 0., 0., 0.])
            });
        }
        out.draws.push(Draw::at(4, [0.; 3], [2.; 4]));
        out.draws.push(Draw::at(5, [0., 0., 11.], [3.; 4]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stroke_spreads_both_pairs_with_the_roots_pinned() {
        let mut show = AtlasMoth;
        let meshes = show.build();
        let mut rx = Rx::default();
        let mut out = Frame::default();
        let pal = Pal(vec![[1.; 3]; 8]);
        let mut span = [0.; 4];
        for step in 0..=8 {
            rx.kick = step as f32 / 8.;
            out.begin();
            show.frame(&rx, &pal, 0., &mut out);
            for i in 0..4 {
                let xf = out.draws[i].xf;
                assert_eq!(xf.point([0.; 3])[0].abs(), 0.13);
                let mut reach = 0.0_f32;
                for v in &meshes[i].verts {
                    let p = xf.point(v.pos);
                    assert!(p[2] - out.cam.pos[2] > 16.);
                    reach = reach.max(p[0].abs());
                }
                assert!(reach > span[i]);
                span[i] = reach;
            }
        }
    }
}
