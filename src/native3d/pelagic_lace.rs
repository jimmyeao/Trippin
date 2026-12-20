//! A perforated mineral test. Each pore owns a rounded lip and a short
//! inner wall. Neighbouring cells meet exactly at shared spherical edges.
use super::{
    mesh::{self, MeshData, V3, Vertex, add, cross, dot, len, mul, norm, sub},
    rx::Rx,
    show::{Cam, Draw, Frame, Pal, Show},
    xf::{Xf, euler},
};
use std::f32::consts::TAU;

pub struct PelagicLace;

fn centres() -> Vec<V3> {
    let mut sites = Vec::new();
    let phi = (1. + 5_f32.sqrt()) * 0.5;
    for a in [-1., 1.] {
        for b in [-phi, phi] {
            sites.extend([[0., a, b], [b, 0., a], [a, b, 0.]].map(norm));
        }
    }
    // Bisect the 30, then 120 edges. At each level there is a gap
    // between the longest edge and the shortest non-edge chord.
    for limit in [1.1, 0.65] {
        for i in 0..sites.len() {
            for j in 0..i {
                if len(sub(sites[i], sites[j])) < limit {
                    sites.push(norm(add(sites[i], sites[j])));
                }
            }
        }
    }
    sites
}

fn connect(m: &mut MeshData, start: u32, count: u32) {
    for i in 0..count {
        let a = start + i;
        let b = start + (i + 1) % count;
        m.idx.extend([a, b, a + count, b, b + count, a + count]);
    }
}

fn skeleton() -> (MeshData, MeshData) {
    let sites = centres();
    let (mut shell, mut needles) = (MeshData::default(), MeshData::default());
    for (i, &c) in sites.iter().enumerate() {
        let axis = if c[1].abs() < 0.95 {
            [0., 1., 0.]
        } else {
            [1., 0., 0.]
        };
        let x = norm(cross(c, axis));
        let y = cross(c, x);
        let mut neighbours: Vec<_> = sites
            .iter()
            .copied()
            .filter(|&q| dot(c, q) > 0.94 && dot(c, q) < 0.999)
            .collect();
        let angle = |q| dot(q, y).atan2(dot(q, x));
        neighbours.sort_by(|&a, &b| angle(a).total_cmp(&angle(b)));
        let sides = neighbours.len();
        let corners: Vec<_> = (0..sides)
            .map(|j| norm(add(c, add(neighbours[j], neighbours[(j + 1) % sides]))))
            .collect();
        let count = (sides * 4) as u32;
        // Profile from the saddle between cells into the shadowed throat.
        for (k, (width, r, h, theta)) in [
            (1., 1., 0., 0_f32),
            (0.84, 1.018, 0.12, -0.23),
            (0.72, 1.016, 0.27, 0.48),
            (0.65, 1.004, 0.38, 1.05),
            (0.63, 0.978, 0.56, 1.57),
            (0.68, 0.933, 0.79, 1.94),
            (0.81, 0.91, 0.9, 2.44),
            (1., 0.904, 1., std::f32::consts::PI),
        ]
        .into_iter()
        .enumerate()
        {
            let start = shell.verts.len() as u32;
            for j in 0..count as usize {
                let a = corners[j / 4];
                let b = corners[(j / 4 + 1) % sides];
                let edge = norm(add(a, mul(sub(b, a), (j % 4) as f32 * 0.25)));
                let radial = norm(sub(edge, mul(c, dot(edge, c))));
                let dir = if width == 1. {
                    edge
                } else {
                    norm(add(c, mul(radial, width * 0.153)))
                };
                shell.verts.push(Vertex {
                    pos: mul(dir, r),
                    n: sub(mul(dir, theta.cos()), mul(radial, theta.sin())),
                    uv: [h, i as f32],
                });
            }
            if k > 0 {
                connect(&mut shell, start - count, count);
            }
        }
        // A few long, hollow-looking tapered spines emerge at junctions.
        if i >= 42 {
            continue;
        }
        let root = corners[0];
        let sx = norm(cross(root, c));
        let sy = cross(root, sx);
        for k in 0..=12 {
            let h = k as f32 / 12.;
            let start = needles.verts.len() as u32;
            for j in 0..10 {
                let a = TAU * j as f32 / 10.;
                let radial = add(mul(sx, a.cos()), mul(sy, a.sin()));
                let pos = add(
                    mul(root, 0.97 + 0.36 * h),
                    mul(radial, 0.007 + 0.037 * (1. - h).powi(3) + 0.009 * h.powi(9)),
                );
                needles.verts.push(Vertex {
                    pos,
                    n: norm(add(radial, mul(root, 0.31 * (1. - h).powi(2)))),
                    uv: [h, i as f32],
                });
            }
            if k > 0 {
                connect(&mut needles, start - 10, 10);
            }
        }
    }
    (shell, needles)
}

impl Show for PelagicLace {
    fn shader(&self) -> &'static str {
        "pelagic_lace.wgsl"
    }
    fn build(&mut self) -> Vec<MeshData> {
        let (shell, needles) = skeleton();
        vec![
            mesh::plane(2., 2.),
            shell,
            needles,
            mesh::sphere(1., 128, 80),
        ]
    }
    fn frame(&mut self, rx: &Rx, pal: &Pal, _dt: f32, out: &mut Frame) {
        let t = TAU * rx.clk / 64.;
        let m = TAU * rx.clk_mh / 32.;
        let dist = 5.1 / out.aspect.min(1.).max(0.2);
        out.cam = Cam {
            pos: [0., 0., -dist],
            look: [0.; 3],
            fov: 34.,
        };
        out.g[0] = [t, m, rx.kick, rx.bass_fast];
        out.g[1] = [out.aspect, TAU * rx.clk_bass / 32., 0., 0.];
        for j in 0..32 {
            let x = j as f32 / 31.;
            let [r, g, b] = pal.hue(0.12 + 0.78 * x);
            out.g[j + 2] = [r * r, g * g, b * b, rx.spec_at(x)];
        }
        out.draws.push(Draw::at(0, [0.; 3], [0.; 4]));
        let rot = euler(21. * t.sin(), rx.clk * 360. / 64., 18. * m.cos());
        for i in 1..=3 {
            out.draws.push(Draw {
                xf: Xf::tr([0.; 3], rot),
                ..Draw::at(i, [0.; 3], [i as f32, 0., 0., 0.])
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pores_and_spines_face_out() {
        assert_eq!(centres().len(), 162);
        let (shell, spines) = skeleton();
        assert_eq!(shell.verts.len(), (12 * 5 + 150 * 6) * 4 * 8);
        assert!(shell.outward_share() > 0.99 && spines.outward_share() > 0.99);
    }
}
