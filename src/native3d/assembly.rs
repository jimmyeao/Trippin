//! Fixed pedestals and rigid links. Only the tool targets and plasma
//! surface follow the music.
use super::lit::h;
use super::mesh::{self, MeshData, add, lerp3, mul, norm, sub};
use super::robot::{self, Kit, RobotMats::*, ik};
use super::rx::Rx;
use super::show::{Draw, Frame, Geometry, Pal, Show};
use super::stage::param;
use crate::showparams::ParamDef;
use std::f32::consts::TAU;

#[derive(Default)]
pub struct Assembly {
    kit: Kit,
    knobs: Option<[f32; 5]>,
}
impl Show for Assembly {
    fn shader(&self) -> &'static str {
        "robot.wgsl"
    }
    fn geometry(&self) -> Geometry {
        Geometry::Instanced
    }
    fn build(&mut self) -> Vec<MeshData> {
        let mut m = robot::meshes();
        m.push(mesh::sphere(1., 128, 80));
        m
    }
    fn params(&self) -> Vec<ParamDef> {
        vec![
            param("hueBase", "Colour", 0., 1., 0.08),
            param("reachAmt", "Reach", 0.5, 1.5, 1.),
            param("armSway", "Arm sway", 0., 2., 1.),
            param("overhead", "Overhead lights", 0., 2., 1.),
            param("coreRipple", "Core ripple", 0.2, 2.5, 1.),
        ]
    }
    fn set_params(&mut self, v: &[f32]) {
        self.knobs = v.try_into().ok();
    }
    fn cut_in(&mut self) {
        self.kit = Kit::default();
    }
    fn frame(&mut self, rx: &Rx, pal: &Pal, _dt: f32, out: &mut Frame) {
        let [base, amount, sway, overhead, ripple] = self.knobs.unwrap_or([0.08, 1., 1., 1., 1.]);
        let mut r = self.kit.frame(rx, pal, out, base, 0.06);
        let core = [0., 9., 0.];
        let t = r.t;
        let orbit = (r.b * TAU / 128.).sin();
        let radius = 56. * (1. - 0.15 * rx.tension + 0.06 * r.phrase.sin());
        r.camera(
            [orbit.sin() * radius, 22. + 2.64 * (r.b * TAU / 64.).sin(), -orbit.cos() * radius],
            [0., 9. + 2. * rx.tension, 0.],
            43.,
        );
        let dir = (r.phrase.sin() * 4.).clamp(-1., 1.);
        let reach = (5.4 + 2.2 * rx.bass_fast + 1.2 * rx.impact) * (1. - 0.25 * rx.tension) * amount;
        let mut tips = [[0.; 3]; 8];
        for (j, tip) in tips.iter_mut().enumerate() {
            let i = j as f32;
            let a = i * TAU / 8. + 0.3;
            let (sn, cs) = a.sin_cos();
            let level = r.band(j);
            let h = r.hue + 0.1 * i;
            let base = [15. * cs, 0., 15. * sn];
            let shoulder = add(base, [0., 4.2, 0.]);
            let th = (0.9 * dir * (t * 0.07 + i).sin() + 0.5 * (t * 0.21 + i * 1.7).sin()) * sway;
            let el = 0.5 * sway * (t * 0.13 + i * 2.1).sin() + 0.2;
            let dist = reach * (0.8 + 0.5 * level);
            // Reverse the excursion, never multiply an accumulated clock by
            // direction. Otherwise a late phrase reversal whips the arm around.
            let (s, c) = (0.7 * sway * dir * (t * 0.09 + i).sin()).sin_cos();
            let x = cs * el.cos() * dist * (1. - 0.3 * th.cos());
            let z = sn * el.cos() * dist;
            let target = add(core, [x * c - z * s, el.sin() * dist, x * s + z * c]);
            let (elbow, wrist) = ik(shoulder, target, 8.8, 8.2, [cs * 0.8, 1.2, sn * 0.8]);
            r.cyl(base, add(base, [0., 1., 0.]), 2.6, Dark);
            r.cyl(add(base, [0., 1., 0.]), shoulder, 1.7, Ceramic);
            for (a, b, width) in [(shoulder, elbow, 1.15), (elbow, wrist, 0.9)] {
                r.cyl(a, b, width, Ceramic);
                r.cyl(lerp3(a, b, 0.45), lerp3(a, b, 0.55), width + 0.07, Glow(h, 0.4 + 1.8 * level));
            }
            for (p, size) in [(shoulder, 1.9), (elbow, 1.45), (wrist, 1.)] {
                r.ball(p, size, Chrome);
            }
            // Blend into the reach limit. Switching to a different tool axis
            // as soon as IK clamps would move the tip three metres in one frame.
            let tool = norm(add([0., -1., 0.], mul(sub(target, wrist), 0.35)));
            *tip = add(wrist, mul(tool, 3.));
            r.cyl(wrist, *tip, 0.38, Dark);
            r.ball(*tip, 0.55 + 0.4 * rx.kick, Glow(h + 0.05, 1.5 + 3. * level + 2. * rx.kick));
        }
        r.out.draws.push(Draw {
            add: true,
            e: [(0.7 + 1.4 * rx.bass_fast + 0.7 * rx.impact) * ripple, 1.3 + 1.1 * rx.high_fast, 0., 0.],
            ..Draw::at(4, core, [17., r.hue + 0.1, 0.8 * r.gain, 0.])
        });
        r.out.mirror_floor(0., 130., 0.33);
        for (j, tip) in tips.into_iter().enumerate() {
            for k in 0..5 {
                let seed = j as i32 * 13 + k;
                let u = h(j as i32 * 7 + k, 3);
                let d = norm([h(seed, 4) - 0.5, h(seed, 5) * 0.8 - 0.1, h(seed, 6) - 0.5]);
                let life = (t * 0.6 + u).rem_euclid(1.);
                let pos = add(add(tip, mul(d, rx.kick * (0.4 + 3.2 * life))), [0., -2. * life * life * rx.kick, 0.]);
                r.out.glow(pos, 0.35 + 0.3 * u, mul(pal.hue(r.hue + 0.05), r.gain * 1.2 * rx.kick * (1. - life)));
            }
        }
        for j in 0..12 {
            let i = j as f32;
            let a = i * TAU / 12.;
            r.shaft(
                [24. * a.cos(), 24., 24. * a.sin()],
                add(core, [1.2 * (r.phrase + i).sin(), 0., 0.]),
                r.hue + 0.04 * (j % 6) as f32,
                overhead * (0.08 + 0.3 * rx.spec_at(i / 11.) + 0.25 * rx.impact),
                0.01,
            );
        }
        r.screen([0., 0.04, 0.], [48., 48.], [80., 80.], true, r.hue + 0.05, r.gain);
        r.air();
    }
}
