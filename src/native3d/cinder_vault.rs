//! Suspended stepped vault. Geometry stays fixed while the light moves.
use super::{
    mesh::{self, MeshData, mul},
    rx::Rx,
    show::{Cam, Draw, Frame, Pal, Show},
    stage::{self, BeamStyle},
    xf::{Xf, euler},
};
use std::f32::consts::TAU;

pub struct CinderVault;

const TIERS: usize = 21;
const STEPS: usize = 6;
const TIP: f32 = 5.6;
const RISE: f32 = 0.34;
const PLINTH: f32 = STEPS as f32 * RISE;
const WALL_HEIGHT: f32 = 48.;

fn radius(i: usize) -> f32 {
    if i < TIERS {
        0.51 + 0.385 * i as f32
    } else {
        1.65 + 0.72 * (i - TIERS) as f32
    }
}

impl Show for CinderVault {
    fn shader(&self) -> &'static str {
        "cinder_vault.wgsl"
    }

    fn build(&mut self) -> Vec<MeshData> {
        let mut meshes = vec![
            mesh::plane(110., WALL_HEIGHT),
            mesh::rounded_box([1.2, 24., 2.], 0.084, 3),
        ];
        for i in 0..TIERS + STEPS {
            let side = 2. * radius(i);
            meshes.push(mesh::rounded_box([side, RISE, side], 0.041, 3));
        }
        meshes
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, _dt: f32, out: &mut Frame) {
        let t = TAU * rx.clk / 64.;
        let m = TAU * rx.clk_mh / 32.;
        let swing = 0.32 * t.sin();
        let dist = 27. + 6. * (1.35 - out.aspect).max(0.);
        out.cam = Cam {
            pos: [
                dist * swing.sin(),
                3.45 + 0.96 * t.cos(),
                -dist * swing.cos(),
            ],
            look: [0., 5.38, 0.],
            fov: 38.,
        };
        out.g[0] = [t, m, rx.kick, rx.bass_fast];
        out.g[1] = [TIP, PLINTH, RISE, rx.clk_bass * TAU / 32.];
        for i in 0..32 {
            let x = i as f32 / 31.;
            let [r, g, b] = pal.hue(0.12 + 0.76 * x);
            out.g[2 + i] = [r * r, g * g, b * b, rx.spec_at(x)];
        }
        // Stop at the waterline so the wall and its reflection never overlap.
        out.draws
            .push(Draw::at(0, [0., WALL_HEIGHT * 0.5, 20.], [0.; 4]));
        // Rows of fluted piers recede into the haze.
        for side in [-1., 1.] {
            for j in 0..12 {
                let z = -9. + 2.5 * j as f32;
                let x = side * (13. - 0.17 * z);
                out.draws
                    .push(Draw::at(1, [x, 12., z], [1., j as f32, side, 0.]));
            }
        }
        for i in 0..TIERS + STEPS {
            let (j, y, orientation) = if i < TIERS {
                (i, TIP, 1.)
            } else {
                (i - TIERS, PLINTH, -1.)
            };
            let pos = [0., y + orientation * (j as f32 + 0.5) * RISE, 0.];
            out.draws.push(Draw {
                xf: Xf::tr(pos, euler(0., 45., 0.)),
                ..Draw::at(i + 2, pos, [2., j as f32, orientation, radius(i)])
            });
        }

        // Four bars each of a fan, twin fans, curtain and split fan.
        // Interpolate landing positions for the first beat after a change.
        let beat = rx.beat_s.rem_euclid(64.);
        let form = (beat / 16.) as usize;
        let f = (beat % 16.).min(1.);
        let blend = f * f * (3. - 2. * f);
        let mut lamp = pal.hue(0.62 + 0.17 * m.sin());
        lamp = lamp.map(|c| c * c);
        out.glow([0., TIP - 0.15, -0.45], 5.6, mul(lamp, 0.91));
        out.glow([0., TIP - 0.08, -0.49], 1.25, [2.5, 1.54, 0.8]);
        for j in 0..25 {
            let x = j as f32 / 12. - 1.;
            let bin = x.abs();
            let amp = rx.spec_at(bin);
            let reach = 4.25 + 5.25 * rx.kick + 1.1 * rx.bass_fast + 0.93 * m.cos();
            // Alternate banks instead of reversing all the rays through
            // one point. Each bank keeps its own spacing through a morph.
            let bank = if j % 2 == 0 { 1. } else { -1. };
            let targets = [
                x,
                0.51 * x + bank * 0.44,
                x * (0.43 + 0.22 * rx.kick),
                (12. * x).clamp(-1., 1.) * (0.43 + 0.57 * bin),
            ];
            let prev = targets[(form + 3) % 4];
            let land = prev + blend * (targets[form] - prev);
            let dest = [
                land * reach,
                PLINTH * (1. - bin) + 0.04 + 0.52 * amp,
                -1.4 - bin * 3.1 + 0.94 * (m + x * 4.).sin(),
            ];
            let tint = pal.hue(0.22 + 0.61 * bin + 0.09 * t.sin()).map(|c| c * c);
            let style = BeamStyle {
                spread: 0.016,
                smoke: 0.88,
                fade: 0.69 + 0.27 * amp,
                core: 84.,
                hot: 0.13,
            };
            stage::beam(
                out,
                [x * 0.34, TIP - 0.03, -0.29],
                dest,
                0.019,
                tint,
                0.48,
                style,
            );
        }
        out.mirror_floor(0., 126., 0.58);
        // Two depths of suspended dust in front of and behind the pyramid.
        for z in [5., -9.] {
            out.draws.push(Draw {
                add: true,
                ..Draw::at(0, [0., 7., z], [3., z, 0., 0.])
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cinder_light_moves_without_disturbing_the_stone_or_camera() {
        let pal = Pal(vec![]);
        let mut rx = Rx::default();
        for step in 0..32 {
            rx.clk = step as f32 * 2.;
            rx.beat_s = rx.clk;
            let (mut a, mut b) = (Frame::default(), Frame::default());
            rx.kick = 0.;
            CinderVault.frame(&rx, &pal, 0., &mut a);
            rx.kick = 1.;
            CinderVault.frame(&rx, &pal, 0., &mut b);
            assert_eq!(a.cam.pos, b.cam.pos);
            assert_eq!(a.draws.len(), b.draws.len());
            for (p, q) in a.draws.iter().zip(&b.draws) {
                assert_eq!(p.xf, q.xf);
            }
            assert_eq!(a.beams.len(), b.beams.len());
            assert!(a.beams.iter().zip(&b.beams).any(|(p, q)| p.end != q.end));
            assert!(b.beams.iter().all(|p| p.end[2] - b.cam.pos[2] > 14.));
        }
    }
}
