//! Four performers on one bar-aligned clock. Strike is the height above
//! contact, so the instrument and the limb always agree about the downbeat.
use super::lit::smooth01;
use super::mesh::{MeshData, add, len, lerp3, sub};
use super::robot::{self, Android, AndroidPose, Kit, PartPool, RobotMats::*};
use super::rx::Rx;
use super::show::{Frame, Geometry, Pal, Show};
use super::stage::param;
use super::xf::{euler, from_to};
use crate::showparams::ParamDef;
use std::f32::consts::{PI, TAU};

#[derive(Default)]
pub struct Band {
    kit: Kit,
    knobs: Option<[f32; 6]>,
}
impl Show for Band {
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
            param("lasers", "Lasers", 0., 3., 1.),
            param("laserSpread", "Laser spread", 0.3, 2., 1.),
            param("wall", "LED wall", 0., 2., 1.),
            param("floor", "Floor", 0., 2., 1.),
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
        let [base, lasers, spread, wall, floor, sway] = self.knobs.unwrap_or([0.5, 1., 1., 1., 1., 1.]);
        let mut r = self.kit.frame(rx, pal, out, base, 0.08);
        let sw = (r.phrase * 0.5).sin() * sway;
        // Look over the singer's shoulder to the kit. Keep both wings in shot.
        r.out.g[1][3] = 1.; // Band lighting only. Kit::frame clears this for other acts.
        r.camera([1. + sw * 2.5, 6.8 + 0.5 * sway * r.phrase.sin(), -13.5 + 1.5 * rx.tension], [0., 4.6, 9.], 48.);
        let play = (1. - rx.calm * 1.6).max(0.);
        drums(&mut r, play);
        bass(&mut r, play);
        keys(&mut r, play);
        singer(&mut r, play);
        for (x, z, w, d, h) in
            [(0., 12.8, 8., 6., 0.2), (-9., 7.4, 7., 5., 0.2), (9., 7.4, 7., 5., 0.4), (-3.2, 3.2, 6., 4., 0.6)]
        {
            r.block([x, 0.12, z], [w, 0.24, d], Dark);
            r.block([x, 0.28, z - d * 0.5 - 0.05], [w, 0.06, 0.06], Glow(r.hue + h, 0.4 + 1.4 * rx.lum));
        }
        r.out.mirror_floor(0., 100., 0.14);
        r.screen([0., 12., 22.], [64., 24.], [64., 24.], false, r.hue + 0.05, r.gain * 0.9 * wall);
        r.screen([0., 0.04, 9.], [40., 24.], [80., 48.], true, r.hue, r.gain * floor);
        r.fan(
            robot::Fan::Band,
            spread * (0.91 - 0.12 * rx.tension + 0.28 * rx.kick),
            lasers * (0.10 + 0.28 * rx.mid_fast + 0.2 * rx.impact) * (0.4 + 0.6 * play),
        );
        r.air();
    }
}
fn strike(b: f32, period: f32) -> f32 {
    0.5 - 0.5 * (TAU * b / period).cos()
}
fn hit(b: f32, period: f32, rate: f32) -> f32 {
    (-b.rem_euclid(period) * rate).exp()
}

fn drums(r: &mut PartPool<'_>, play: f32) {
    let b = r.b;
    let t = b * PI;
    let rx = r.rx;
    let h = r.hue;
    let amp = play * (0.6 + 0.4 * rx.bass_fast);
    let snare = [0.7, 3.9, 11.8];
    let hat = [-1.9, 4.4, 12.3];
    let crash = [-3., 6., 12.4];
    let hh = strike(b, 0.5);
    let sn = strike(b - 1., 2.);
    let pedal = strike(b, 1.);
    let d = ((b + 8.).rem_euclid(16.) - 8.).abs();
    // The right arm is already over the hat, on the crash side of the
    // kit. Keep the snare arm clear of the chest during that reach.
    let right = lerp3(
        add(hat, [0., 0.35 + 0.55 * hh * amp, 0.]),
        add(crash, [0.5, 0.3 + 0.7 * (d / 0.4).min(1.), -0.5]),
        smooth01(1. - d / 0.8) * play,
    );
    let p = AndroidPose {
        pelvis: [0., 3.07 - 0.30 * pedal * play, 14.],
        yaw: 0.,
        chest: [14. + 4. * rx.kick, 6. * (t * 0.5).sin() * play, 3. * (t * 0.25).sin()],
        head: [5. * (t * 2.).cos() * play + 2. * rx.kick, 10. * (t * 0.25).sin(), 3. * (t * 0.5).sin()],
        hands: [add(snare, [0., 0.3 + 1.2 * sn * amp, 0.]), right],
        feet: [[0.35, 0.6 + 0.45 * pedal * amp, 12.15], [-1.5, 0.6 + 0.3 * sn * play, 12.3]],
        eye: 0.4 + 0.6 * rx.bass_fast,
        core: 0.3 + 0.9 * rx.bass_fast + 0.4 * rx.impact,
    };
    Android { height: 8., phones: true }.apply(r, p, h);
    r.cyl([0., 1.85, 10.45], [0., 1.85, 11.55], 1.5, Chrome);
    r.cyl([0., 1.85, 10.43], [0., 1.85, 10.47], 1.37, Glow(h, 0.3 + 3. * hit(b, 1., 9.) * play));
    let tom = hit(b - 3.5, 4., 9.) * play * (0.4 + 0.6 * rx.mid_fast);
    for (at, depth, radius, offset, light) in [
        (snare, 0.35, 1., 0.12, 3.2 * hit(b - 1., 2., 9.) * play),
        ([-0.5, 4.5, 11.4], 0.5, 0.8, 0.25, 2.4 * tom),
        ([1.9, 4.4, 11.9], 0.6, 0.9, 0.35, 1.92 * tom),
    ] {
        r.cyl(add(at, [0., -depth, 0.]), at, radius, Chrome);
        r.cyl(at, add(at, [0., 0.04, 0.]), radius * 0.92, Glow(h + offset, 0.3 + light));
    }
    r.cyl(add(hat, [0., -0.06 - 0.05 * hh * play, 0.]), hat, 0.95, Chrome);
    r.cyl(add(hat, [0., 0.18 + 0.1 * hh * play, 0.]), add(hat, [0., 0.24 + 0.1 * hh * play, 0.]), 0.95, Chrome);
    let tilt = 0.035 * (t * 4.).sin() * hit(b, 16., 3.) * play;
    r.cyl(add(crash, [-tilt, 0., 0.]), add(crash, [tilt, 0.08, 0.]), 1.5, Chrome);
    for at in [hat, crash, snare] {
        r.cyl([at[0], 0.24, at[2]], at, 0.065, Chrome);
    }
    r.cyl([0., 0.24, 14.], [0., 2.55, 14.], 0.1, Chrome);
    r.cyl([0., 2.55, 14.], [0., 2.75, 14.], 0.75, Chrome);
}

fn bass(r: &mut PartPool<'_>, play: f32) {
    let b = r.b;
    let t = b * PI;
    // The bass and fretting hand ride the player's downstroke together.
    let dip = 0.21 * (1. - strike(b, 1.)) + 0.40 * r.rx.kick;
    let pelvis = [-9. + 0.3 * (t * 0.5).sin() * play, 4.08 - dip * play, 8.];
    let body = add(pelvis, [0., 0.32, -0.96]);
    let end = add(body, [3.4, 1., -0.4]);
    let notes = [0.38, 0.62, 0.5, 0.82];
    let note = (b * 0.5).floor().rem_euclid(4.) as usize;
    let u = smooth01(b.rem_euclid(2.) * 3.);
    let fret = notes[(note + 3) & 3] * (1. - u) + notes[note] * u;
    let left = add(lerp3(add(body, [0.6, 0.15, -0.2]), end, fret), [0., 0.25, -0.35]);
    let right = add(body, [-0.55, 0.05 + 0.22 * strike(b, 0.5), -0.55]);
    let p = AndroidPose {
        pelvis,
        yaw: -20.,
        chest: [8., 10. * play, 4. * (t * 0.5).sin()],
        head: [8. * (2. * t).cos() * play - 4., 15. * (t * 0.25).sin(), 0.],
        hands: [lerp3(add(body, [0.2, -0.6, -0.3]), left, play), lerp3(add(body, [-0.4, -0.7, -0.3]), right, play)],
        feet: [[-8.45, 0.62, 8.], [-9.55, 0.62 + 0.25 * strike(b, 1.) * play, 8.]],
        eye: 0.4 + 0.6 * r.rx.bass_fast,
        core: 0.3 + 0.9 * r.rx.bass_fast,
    };
    let hue = r.hue + 0.2;
    Android { height: 8., phones: false }.apply(r, p, hue);
    r.ellipsoid(body, euler(0., 0., -15.), [1.9, 2.6, 0.45], Dark);
    let nd = sub(end, body);
    let q = from_to([1., 0., 0.], nd);
    let mid = lerp3(body, end, 0.5);
    r.rotated(mid, q, [len(nd), 0.22, 0.12], Dark);
    r.rotated(
        add(mid, [0., 0.13, -0.08]),
        q,
        [len(nd), 0.03, 0.02],
        Glow(r.hue + 0.25, 0.5 + 2.5 * r.rx.mid_fast * play),
    );
}

fn keys(r: &mut PartPool<'_>, play: f32) {
    let b = r.b;
    let t = b * PI;
    let notes = |step: i32| {
        let pat = [0, 4, 7, 12, 7, 4, 9, 14];
        let i = step.rem_euclid(8) as usize;
        let shift = if step.rem_euclid(32) / 8 == 2 { 2 } else { 0 };
        [2 + pat[i] / 2 + shift, 13 - pat[(i + 3) & 7] / 3]
    };
    let step = (b * 2.).floor() as i32;
    let down = notes(step);
    let next = notes(step + 1);
    let press = [strike(b, 0.5), strike(b - 0.5, 1.)];
    let x = |key: i32| 9. + (key as f32 - 7.5) * 0.28;
    let mut hands = [[0.; 3]; 2];
    // Move across the keys while raised, arriving before contact.
    let mix = smooth01(((b * 2.).rem_euclid(1.) - 0.2) / 0.6);
    for i in 0..2 {
        let dx = x(down[i]) * (1. - mix) + x(next[i]) * mix;
        hands[1 - i] = [
            (9. + (i as f32 - 0.5) * 1.4) * (1. - play) + dx * play,
            4.1 + 0.45 * press[i] * play,
            6.1 - i as f32 * 0.1,
        ];
    }
    let p = AndroidPose {
        pelvis: [9., 4.08 - 0.32 * t.cos().abs() * play, 8.],
        yaw: 0.,
        chest: [14., 8. * (t * 0.25).sin(), 3. * (t * 0.5).sin()],
        head: [6. * (t * 2.).cos() * play + 3., 14. * (t * 0.125).sin(), 0.],
        hands,
        feet: [[9.55, 0.62, 8.], [8.45, 0.62, 8.]],
        eye: 0.4 + 0.6 * r.rx.mid_fast,
        core: 0.3 + 0.9 * r.rx.mid_fast,
    };
    let hue = r.hue + 0.4;
    Android { height: 8., phones: false }.apply(r, p, hue);
    r.block([9., 3.55, 6.1], [5., 0.4, 1.5], Dark);
    for j in 0..16 {
        let a = if j == down[0] { 1. - smooth01(press[0] / 0.35) } else { 0. };
        let b = if j == down[1] { 1. - smooth01(press[1] / 0.35) } else { 0. };
        let depth = (a + b) * play;
        let pos = [x(j), 3.8 - 0.04 * depth, 6.15];
        r.block(pos, [0.24, 0.06, 1.1], Ceramic);
        r.block(
            add(pos, [0., 0.045, 0.45]),
            [0.22, 0.03, 0.2],
            Glow(r.hue + 0.04 * j as f32, 0.1 + 3.5 * depth + 0.8 * r.rx.spec_at(j as f32 / 15.)),
        );
    }
    for x in [7., 11.] {
        r.cyl([x, 0.24, 6.1], [x, 3.4, 6.1], 0.08, Chrome);
    }
}

fn singer(r: &mut PartPool<'_>, play: f32) {
    let t = r.b * PI;
    let rx = r.rx;
    // Leave the drummer a clear sightline past the gesturing hand.
    let dip = 0.25 * (1. - strike(r.b, 2.)) + 0.46 * rx.kick;
    let pelvis = [-3.4 + 0.28 * (t * 0.25).sin(), 4.08 - dip * play, 3.5];
    let mic = add(pelvis, [-0.3, 2.89, -1.4]);
    let gesture = [-1., 4.4 + 2.6 * (1. - strike(r.b, 2.)) * (0.5 + 0.5 * rx.mid_fast) * play, 2.3];
    let up = (rx.impact * 2.2).min(1.);
    let p = AndroidPose {
        pelvis,
        yaw: 0.,
        chest: [6. + 5. * rx.kick, 8. * (t * 0.5).sin() * play, 5. * (t * 0.5).sin()],
        head: [8. * (2. * t).cos() * play - 5., 18. * (t * 0.125).sin(), 6. * (t * 0.25).sin()],
        hands: [lerp3(gesture, [-1.2, 9.6 + 0.8 * t.sin(), 2.7], up), lerp3(mic, [-5.6, 9.4 - 0.8 * t.sin(), 2.7], up)],
        feet: [[-2.6, 0.62, 3.5], [-3.8, 0.62 + 0.2 * strike(r.b, 1.) * play, 3.7]],
        eye: 0.4 + 0.6 * rx.mh_fast,
        core: 0.3 + 0.9 * rx.mh_fast + 0.5 * rx.impact,
    };
    let hue = r.hue + 0.6;
    Android { height: 8., phones: true }.apply(r, p, hue);
    let joint = add(mic, [0., -0.2, 0.3]);
    r.cyl([-3.5, 0.24, 2.4], joint, 0.07, Chrome);
    r.cyl(joint, add(mic, [0., 0.1, 0.05]), 0.16, Chrome);
    r.ball(add(mic, [0., 0.17, 0.]), 0.17, Glow(r.hue + 0.6, 0.2 + 1.3 * rx.mid_fast));
}
