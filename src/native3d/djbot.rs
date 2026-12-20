//! DjStation works in its own stage coordinates. The club moves the whole
//! rig back and up in scale, the battle places two copies side by side.
use super::decks::Decks;
use super::mesh::{MeshData, add, mul};
use super::robot::{self, Android, AndroidPose, Kit, PartPool, RobotMats::*};
use super::rx::{Rx, follow};
use super::show::{Frame, Geometry, Pal, Show};
use super::stage::param;
use super::xf::{Xf, euler};
use crate::showparams::ParamDef;
use std::f32::consts::{PI, TAU};

#[derive(Default)]
pub(super) struct Station {
    weights: [[f32; 4]; 2],
    angles: [f32; 2],
    started: bool,
}

impl Station {
    pub(super) fn draw(&mut self, r: &mut PartPool<'_>, decks: &mut Decks, root: Xf, hue: f32, activity: f32, dt: f32) {
        let rx = r.rx;
        let b = r.b;
        let bt = b * PI;
        let kick = rx.kick;
        let sway = (bt * 0.25).sin();
        let first = r.out.draws.len();
        let pelvis = [0.25 * sway, 4.59 - 0.14 * kick - 0.05 * bt.cos().abs(), 4.45];
        let chest = [20. + 5. * rx.bass_fast, 12. * r.phrase.sin(), 4. * sway];
        let head = [8. * kick + 4. * (2. * bt).cos() - 6., 24. * (r.phrase * 0.5).sin(), 5. * sway];
        let stroke = [
            activity * (0.55 * bt.sin() * (0.6 + rx.mid_fast) + 0.25 * (4. * bt).sin()),
            activity * (0.5 * (bt + PI * 0.5).sin() * (0.6 + rx.mid_fast) + 0.2 * (2. * bt).sin()),
        ];
        let routine = if activity < 0.5 { 3 } else { (b / 16.).floor() as i32 & 3 };
        let air = (rx.impact * 2.2).min(1.);
        let phones = ((rx.tension - 0.45) * 3.).clamp(0., 1.) * (1. - air);
        let cross = (bt * 0.125).sin();
        // The mixer faces the performer. Map both wrist targets and record
        // centres through the same table transform as the physical controls.
        let table = Xf::trs([0., 4.24, 1.68], euler(0., 180., 0.), [0.77; 3]);
        let mut hands = [[0.; 3]; 2];
        for (i, side) in [1., -1.].into_iter().enumerate() {
            let centre = table.point([-4.03 * side - 0.505, 1.43, -0.23]);
            let angle = stroke[i] + if i == 0 { -0.65 } else { 0.65 };
            let record = add(centre, [0.65 * angle.sin(), 0.34 + 0.05 * kick, 0.56 * angle.cos()]);
            let mixer = if i == 0 {
                table.point([-0.68 + 0.18 * (bt * 0.5).sin(), 1.58, -0.85 + 0.32 * sway])
            } else {
                table.point([0.45 * cross, 1.58, -1.82])
            };
            let pump = [side * (2.6 + 0.6 * (bt * 0.5).sin()), 11.1 + 0.7 * side * bt.sin(), 2.4];
            let ear = add(pelvis, [-0.64, 3.22, -1.25]);
            let selected = if i == 0 {
                if routine == 1 { 1 } else { 0 }
            } else {
                match routine {
                    2 => 2,
                    3 => 0,
                    _ => 1,
                }
            };
            let phone = if i == 1 { phones } else { 0. };
            let mut target = [0., 0., air, phone];
            target[selected] += (1. - air) * (1. - phone);
            let mut total = 0.;
            for (j, pos) in [record, mixer, pump, ear].into_iter().enumerate() {
                let w = &mut self.weights[i][j];
                *w = if self.started { follow(*w, target[j], 3., 3., dt) } else { target[j] };
                hands[i] = add(hands[i], mul(pos, *w));
                total += *w;
            }
            hands[i] = mul(hands[i], 1. / total.max(0.001));
            // Brake the short way round. Only a scratch reverses the vinyl.
            let grip = self.weights[i][0];
            let angle = self.angles[i] + r.delta * PI * 0.5 * (1. - grip);
            let diff = (stroke[i] * 2.2 - angle + PI).rem_euclid(TAU) - PI;
            self.angles[i] = (angle + diff * grip * (1. - (-12. * dt).exp())).rem_euclid(TAU);
        }
        self.started = true;
        let pose = AndroidPose {
            pelvis,
            yaw: 0.,
            chest,
            head,
            hands,
            feet: [[0.55, 0.43, 4.6], [-0.55, 0.43, 4.6]],
            eye: (0.4 + 0.6 * rx.lum) * (0.5 + 0.5 * activity),
            core: 0.3 + 0.7 * rx.bass_fast + 0.5 * rx.impact,
        };
        Android { height: 9., phones: true }.apply(r, pose, hue);
        r.block([0., 2.10, -0.29], [10.8, 4.2, 0.26], Dark);
        for x in [-5.28, 5.28] {
            r.block([x, 2.10, 1.36], [0.24, 4.2, 3.3], Dark);
        }
        for (y, h) in [(4.12, hue + 0.1), (0.15, hue + 0.3)] {
            r.block([0., y, -0.43], [10.8, 0.09, 0.06], Glow(h, 0.4 + 1.4 * rx.lum));
        }
        let start = r.out.draws.len();
        let mut music = rx.clone();
        music.beat_s = b;
        decks.station(r.out, &music, dt, self.angles, cross);
        for d in &mut r.out.draws[start..] {
            d.xf = table.then(&d.xf);
        }
        for d in &mut r.out.draws[first..] {
            d.xf = root.then(&d.xf);
        }
    }
    pub(super) fn halo(r: &mut PartPool<'_>, root: Xf, hue: f32, activity: f32) {
        let first = r.out.draws.len();
        let level = (0.6 + 1.6 * r.rx.lum + 0.8 * r.rx.bass_fast) * (0.3 + 0.7 * activity);
        r.cyl([0., 8., 7.4], [0., 8., 7.3], 4.6, Glow(hue + 0.1, level));
        r.cyl([0., 8., 7.29], [0., 8., 7.], 4.3, Dark);
        for d in &mut r.out.draws[first..] {
            d.xf = root.then(&d.xf);
        }
    }
}

#[derive(Default)]
pub struct DjBot {
    kit: Kit,
    station: Station,
    decks: Decks,
    club: Option<super::robot_club::Crowd>,
    knobs: Option<[f32; 6]>,
}
impl DjBot {
    pub fn club() -> Self {
        Self { club: Some(Default::default()), ..Default::default() }
    }
}
impl Show for DjBot {
    fn shader(&self) -> &'static str {
        "robot.wgsl"
    }
    fn geometry(&self) -> Geometry {
        Geometry::Instanced
    }
    fn params(&self) -> Vec<ParamDef> {
        vec![
            param("hueBase", "Colour", 0., 1., 0.5),
            param("lasers", "Lasers", 0., 3., 1.),
            param("laserSpread", "Laser spread", 0.3, 2., 1.),
            param("shafts", "Light shafts", 0., 3., 1.),
            param("wall", "LED wall", 0., 2., 1.),
            param("sway", "Camera sway", 0., 2., 1.),
        ]
    }
    fn set_params(&mut self, v: &[f32]) {
        self.knobs = v.try_into().ok();
    }
    fn build(&mut self) -> Vec<MeshData> {
        let mut m = robot::meshes();
        self.decks.build_station(&mut m);
        if let Some(c) = &mut self.club {
            c.build(&mut m);
        }
        m
    }
    fn cut_in(&mut self) {
        self.kit = Kit::default();
        self.station = Station::default();
        self.decks.reset_station();
    }
    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        let [base, lasers, spread, shafts, wall, sway] = self.knobs.unwrap_or([0.5, 1., 1., 1., 1., 1.]);
        let mut r = self.kit.frame(rx, pal, out, base, 0.08);
        let hue = r.hue;
        let sw = (r.phrase * 0.5).sin() * sway;
        let (z, scale) = if self.club.is_some() {
            // Keep the bottom ray at shoulder height in the first row.
            r.camera([sw * 4., 7.42 + 0.13 * sway * r.phrase.sin(), -8.5 + 0.55 * rx.tension], [0., 11.45, 36.], 52.);
            (36., 1.5)
        } else {
            r.camera([sw * 5., 6.5 + 0.5 * sway * r.phrase.sin(), -6.8 + 1.5 * rx.tension], [0., 7., 4.], 52.);
            (0., 1.)
        };
        let root = Xf::trs([0., 0., z], super::xf::I3, [scale; 3]);
        self.station.draw(&mut r, &mut self.decks, root, hue, 1., dt.clamp(0.0001, 0.05));
        r.out.mirror_floor(0., 110., 0.35);
        Station::halo(&mut r, root, hue, 1.);
        r.screen(
            root.point([0., 11., 14.]),
            [46. * scale, 22. * scale],
            [92., 44.],
            false,
            hue + 0.05,
            r.gain * 0.9 * wall,
        );
        r.fan(robot::Fan::Booth { z, scale }, spread, lasers * (0.3 + 0.7 * rx.mid_fast + 0.4 * rx.impact));
        for j in 0..6 {
            let i = j as f32;
            let x = (i - 2.5) * 6.;
            r.shaft(
                root.point([x, 0., 12.]),
                root.point([x + 5. * (r.phrase + i).sin(), 30., 8.]),
                base + 0.08 * i,
                shafts * (0.05 + 0.14 * rx.spec_at(i / 5.)),
                0.004,
            );
        }
        if let Some(c) = &self.club {
            c.draw(&mut r);
        }
        r.air();
    }
}
