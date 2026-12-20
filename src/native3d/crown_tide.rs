//! A suspended splash. The collar and the beads share the same set of
//! tip coordinates, including on frame one after a cut.
use super::{
    mesh::{self, MeshData},
    rx::Rx,
    show::{Cam, Draw, Frame, Pal, Show},
    xf::{Xf, euler},
};
use std::f32::consts::TAU;

pub struct CrownTide;
const TIPS: usize = 20;
const ROOT: f32 = 4.65;

fn collar() -> MeshData {
    // Looking into the splash we see the inside on the far half.
    let mut m = mesh::grid(TIPS * 24, 32);
    let back = m.idx.chunks_exact(3).flat_map(|t| [t[0], t[2], t[1]]).collect::<Vec<_>>();
    m.idx.extend(back);
    m
}

impl Show for CrownTide {
    fn shader(&self) -> &'static str {
        "crown_tide.wgsl"
    }

    fn build(&mut self) -> Vec<MeshData> {
        vec![collar(), mesh::sphere(1., 20, 12), mesh::quad_up(32., 32.)]
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, _dt: f32, out: &mut Frame) {
        let sweep = TAU * rx.clk / 32.;
        let phi = 0.45 * (TAU * rx.clk_bass / 64.).sin();
        out.cam = Cam {
            pos: [17.9 * phi.sin(), 7.5 + 0.48 * sweep.sin(), -17.9 * phi.cos()],
            look: [0., 2.12, 0.],
            fov: 35.,
        };
        let height = 1.39 + 1.42 * rx.kick + 0.44 * rx.bass_fast;
        let spread = 0.62 + 1.02 * rx.kick + 0.23 * rx.impact;
        out.g[0] = [ROOT, height, spread, TIPS as f32];
        out.g[1] = [sweep, rx.kick, rx.bass_fast, rx.clk_mh * TAU / 16.];
        for (i, hue) in [0.23, 0.54, 0.84].into_iter().enumerate() {
            let [r, g, b] = pal.hue(hue + 0.056 * sweep.sin());
            out.g[i + 2] = [r * r, g * g, b * b, 1.];
        }
        out.draws.push(Draw::at(0, [0.; 3], [0.; 4]));
        for i in 0..TIPS {
            let angle = TAU * i as f32 / TIPS as f32;
            let (s, c) = angle.sin_cos();
            let amp = rx.spec_at((i % 10) as f32 / 9.);
            let wave = (3. * angle + sweep).sin();
            let peak = 0.48 + 0.98 * amp + 0.21 * wave + 0.25 * rx.kick;
            let lip = 0.16 + 0.28 * amp;
            let size = 0.127 + 0.064 * amp;
            out.g[5 + i] = [peak, lip, 0., 0.];
            // At rest the lower end of each drop touches the meniscus.
            // Pull free on a hit, with more throw on the tallest jets.
            let radius = ROOT + spread + lip + 0.19 * rx.kick;
            let lift = rx.kick * (0.28 + 0.26 * amp);
            let stretch = size * (1.17 + 0.28 * rx.kick);
            let centre = [radius * c, height + peak + stretch + lift, radius * s];
            out.draws.push(Draw {
                xf: Xf::trs(centre, euler(0., 0., 0.), [size, stretch, size]),
                ..Draw::at(1, centre, [1.; 4])
            });
        }
        out.mirror_floor(0., 90., 0.68);
        out.draws.push(Draw { add: true, ..Draw::at(2, [0., 0.008, 0.], [2.; 4]) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn droplets_stay_above_their_own_tips_and_clear_of_camera() {
        let mut show = CrownTide;
        let mut rx = Rx::default();
        let mut out = Frame::default();
        let pal = Pal(vec![[1.; 3]; 8]);
        for k in 0..=12 {
            rx.kick = k as f32 / 12.;
            rx.clk_bass = 64. * rx.kick;
            rx.bass_fast = 1.;
            rx.impact = 1.;
            rx.spec.fill(1.);
            out.begin();
            show.frame(&rx, &pal, 0., &mut out);
            assert_eq!(out.draws.len(), TIPS + 2);
            for i in 0..TIPS {
                let p = out.draws[1 + i].xf.point([0., -1., 0.]);
                let h = out.g[0][1] + out.g[5 + i][0];
                assert!((p[1] - h - 0.54 * rx.kick).abs() < 1e-4);
                assert!(mesh::len(mesh::sub(p, out.cam.pos)) > 10.);
            }
        }
    }
}
