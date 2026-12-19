//! Seven dancers share a knee dip. All the routine offsets are whole
//! or half beats, including the arms that snap between right angles.
use super::lit::smooth01;
use super::mesh::{MeshData, add, lerp3, mul};
use super::robot::{self, Android, AndroidPose, Kit};
use super::rx::Rx;
use super::show::{Frame, Geometry, Pal, Show};
use super::stage::param;
use crate::showparams::ParamDef;
use std::f32::consts::PI;

#[derive(Default)]
pub struct Rave {
    kit: Kit,
    knobs: Option<[f32; 7]>,
}
fn stair(x: f32) -> f32 {
    (x.floor() + smooth01((x.rem_euclid(1.) - 0.62) / 0.38)) * PI * 0.5
}
impl Show for Rave {
    fn shader(&self) -> &'static str {
        "robot.wgsl"
    }
    fn geometry(&self) -> Geometry {
        Geometry::Instanced
    }
    fn build(&mut self) -> Vec<MeshData> {
        robot::meshes()
    }
    fn params(&self) -> Vec<ParamDef> {
        vec![
            param("hueBase", "Colour", 0., 1., 0.5),
            param("energy", "Dance energy", 0.3, 1.6, 1.),
            param("spread", "Spread", 0.6, 1.4, 1.),
            param("spots", "Spotlights", 0., 2., 1.),
            param("lasers", "Lasers", 0., 3., 1.),
            param("wall", "LED wall", 0., 2., 1.),
            param("sway", "Camera sway", 0., 2., 1.),
        ]
    }
    fn set_params(&mut self, v: &[f32]) {
        self.knobs = v.try_into().ok();
    }
    fn cut_in(&mut self) {
        self.kit = Kit::default();
    }
    fn frame(&mut self, rx: &Rx, pal: &Pal, _dt: f32, out: &mut Frame) {
        let [base, energy, spread, spots, lasers, wall, sway] = self.knobs.unwrap_or([0.5, 1., 1., 1., 1., 1., 1.]);
        let mut r = self.kit.frame(rx, pal, out, base, 0.1);
        let sw = (r.phrase * 0.5).sin() * sway;
        r.camera([sw * 9., 6.5 + 1.2 * sway * r.phrase.sin(), -27. + 5. * rx.tension], [0., 4.6, 5.], 49.);
        let dir = (r.phrase.sin() * 4.).clamp(-1., 1.);
        let up = (rx.impact * 2.2).min(1.);
        let tight = (1. - 0.18 * rx.tension) * spread;
        let kick = rx.kick;
        let line = [(0., 9.), (-5.5, 6.5), (5.5, 6.5), (-11., 3.5), (11., 3.5), (-16.5, 0.5), (16.5, 0.5)];
        for (j, (x, z)) in line.into_iter().enumerate() {
            let x = x * tight;
            let level = r.band(j);
            let amp = (0.45 + 0.7 * level) * energy;
            let offset = (j % 4) as f32;
            let t = (r.b + offset) * PI;
            let wave = (t * 0.5).sin();
            let hop = ((r.b + offset * 0.5) * PI).sin().max(0.);
            let jump = if j % 5 == 4 { hop * amp } else { 0. };
            let y = 3.57 - 0.315 * kick * amp - 0.245 * (r.b * PI).cos().abs() + 0.98 * jump;
            let pelvis = [x + 0.4 * (t * 0.25).sin() * dir, y, z];
            let mut hands = [[0.; 3]; 2];
            for (i, s) in [1., -1.].into_iter().enumerate() {
                let a = stair(r.b * 0.5 + offset + i as f32 * 0.5);
                let w = ((r.b + offset + i as f32 * 0.5) * PI * 0.5).sin();
                let hand = match j % 5 {
                    0 => [s * 0.2, 0.18 + 0.32 * (wave * s).max(0.) * amp, -0.1],
                    1 => [s * (0.2 + 0.1 * a.cos() * amp), 0.28 + 0.2 * a.sin() * amp, -0.06],
                    2 => [s * 0.3, 0.3 + 0.12 * w * amp, -0.05],
                    3 => [s * (0.04 + 0.14 * (1. - kick) * (0.4 + 0.6 * amp)), 0.5 + 0.04 * amp, -0.1],
                    _ => [s * 0.2, 0.22 + 0.28 * hop * amp, -0.12],
                };
                hands[i] = add([x, y, z], mul(lerp3(hand, [s * 0.22, 0.52 + 0.04 * w, -0.08], up), 7.));
            }
            let pose = AndroidPose {
                pelvis,
                yaw: 12. * (t * 0.125).sin() * dir,
                chest: [5. + 8. * kick * amp, 22. * (t * 0.25).sin() * dir * amp, 6. * wave],
                head: [6. * kick + 3. * (t * 2.).cos(), 18. * (t * 0.125).sin(), 4. * (t * 0.25).sin()],
                hands,
                feet: [[x + 0.49, 0.34 + 0.7 * jump, z - 0.14], [x - 0.49, 0.34, z - 0.14]],
                eye: 0.4 + 0.6 * level,
                core: 0.3 + 0.8 * level + 0.4 * rx.impact,
            };
            let hue = r.hue + 0.09 * j as f32;
            Android { height: 7., phones: j % 2 == 0 }.apply(&mut r, pose, hue);
        }
        r.out.mirror_floor(0., 105., 0.32);
        for (j, (x, z)) in line.into_iter().enumerate() {
            let x = x * tight;
            let h = r.hue + 0.09 * j as f32;
            let level = r.band(j);
            r.shaft(
                [x + 3. * (r.phrase + j as f32).sin(), 26., z + 3.],
                [x, 0., z],
                h,
                spots * (0.07 + 0.22 * level + 0.2 * rx.impact),
                0.012,
            );
            // A horizontal pool stays under the feet at any viewing angle.
            r.out.draws.push(super::show::Draw {
                mesh: 3,
                xf: super::xf::Xf::trs([x, 0.1, z], super::xf::euler(90., 0., 0.), [6. + 4. * level; 3]),
                p: [19., h, r.gain * (0.2 + 0.6 * level), 0.],
                e: [0.; 4],
                add: true,
            });
        }
        r.screen([0., 0.04, 6.], [60., 40.], [90., 60.], true, r.hue, r.gain);
        r.screen([0., 13., 22.], [72., 26.], [96., 36.], false, r.hue + 0.1, r.gain * 0.9 * wall);
        for j in 0..10 {
            let i = j as f32;
            let u = (i - 4.5) / 4.5;
            let a = u * 0.8 + 0.5 * (r.phrase + i * 0.5).sin();
            let from = [u * 28., 0.4, 19.];
            r.laser(
                from,
                add(from, [a.sin() * 20., 24., -6. * a.cos()]),
                r.hue + 0.06 * i,
                lasers * (0.25 + 0.6 * rx.mid_fast),
            );
        }
        r.air();
    }
}
