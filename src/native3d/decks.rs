//! Two continuously playing direct drives. Pitch follows the record BPM within the physical slider range.
use super::booth::{Booth, Mix, Mixer, mixer_shot};
use super::gear_mesh::*;
use super::maps::Map;
use super::mesh::{self, MeshData, V3, add, lerp3, mul, norm, sub};
use super::rx::{Rx, follow};
use super::show::{Frame, Geometry, Pal, Screen, Show};
use super::xf::{Xf, euler, look_rotation};
use crate::showparams::ParamDef;
use std::f32::consts::PI;

#[derive(Clone, Default)]
struct Parts {
    tt_plate: Part,
    tt_body: Part,
    foot: Part,
    platter: Part,
    band: Part,
    slip: Part,
    record: Part,
    spindle: Part,
    power_body: Part,
    power_cap: Part,
    start: Part,
    speed: Part,
    led_small: Part,
    target: Part,
    target_tip: Part,
    pitch_cap: Part,
    pitch_line: Part,
    ring: Part,
    base_alu: Part,
    post: Part,
    gimbal: Part,
    arm_tube: Part,
    weight: Part,
    headshell: Part,
    cart: Part,
    guard: Part,
    lift: Part,
    collar: Part,
    rest_post: Part,
    rest_cradle: Part,
    cue_lever: Part,
    adapter: Part,
    hinge: Part,
    knob: Part,
}
impl Parts {
    fn build(m: &mut Vec<MeshData>) -> Self {
        Self {
            tt_plate: Part::new(m, mesh::rounded_box([4.53, 0.15, 3.53], 0.02, 3)),
            tt_body: Part::new(m, mesh::rounded_box([4.47, 0.70, 3.47], 0.06, 3)),
            foot: Part::new(
                m,
                lathe(
                    &[[0.0, 0.0], [0.36, 0.0], [0.36, 0.0], [0.36, -0.36], [0.36, -0.36], [0.31, -0.42], [0.0, -0.42]],
                    48,
                    false,
                ),
            ),
            platter: Part::new(
                m,
                lathe(
                    &[
                        [0.0, 0.10],
                        [1.62, 0.10],
                        [1.62, 0.10],
                        [1.66, 0.08],
                        [1.66, 0.08],
                        [1.66, -0.17],
                        [1.66, -0.17],
                        [1.40, -0.17],
                    ],
                    128,
                    false,
                ),
            ),
            band: Part::new(m, lathe(&[[1.664, 0.075], [1.664, -0.16]], 256, true)),
            slip: Part::new(m, lathe(&[[0.0, 0.13], [1.50, 0.13], [1.50, 0.13], [1.50, 0.10]], 128, false)),
            record: Part::new(
                m,
                lathe(
                    &[[0.04, 0.152], [1.47, 0.15], [1.49, 0.158], [1.51, 0.152], [1.51, 0.152], [1.51, 0.13]],
                    160,
                    false,
                ),
            ),
            spindle: Part::new(
                m,
                lathe(&[[0.0, 0.30], [0.025, 0.295], [0.035, 0.27], [0.035, 0.27], [0.035, 0.10]], 24, false),
            ),
            power_body: Part::new(m, lathe(&[[0.0, 0.26], [0.15, 0.26], [0.15, 0.26], [0.155, 0.0]], 48, false)),
            power_cap: Part::new(m, knob(0.13, 0.13)),
            start: Part::new(m, mesh::rounded_box([0.43, 0.08, 0.35], 0.015, 3)),
            speed: Part::new(m, mesh::rounded_box([0.22, 0.05, 0.10], 0.012, 3)),
            led_small: Part::new(m, mesh::rounded_box([0.05, 0.012, 0.025], 0.004, 2)),
            target: Part::new(m, lathe(&[[0.07, 0.31], [0.075, 0.30], [0.075, 0.30], [0.08, 0.0]], 32, false)),
            target_tip: Part::new(m, lathe(&[[0.0, 0.315], [0.06, 0.31], [0.06, 0.31], [0.06, 0.29]], 32, false)),
            pitch_cap: Part::new(m, mesh::rounded_box([0.26, 0.15, 0.20], 0.025, 3)),
            pitch_line: Part::new(m, mesh::rounded_box([0.22, 0.004, 0.016], 0.001, 1)),
            ring: Part::new(m, knob(0.47, 0.10)),
            base_alu: Part::new(
                m,
                lathe(&[[0.0, 0.26], [0.28, 0.26], [0.28, 0.26], [0.30, 0.10], [0.30, 0.10], [0.30, 0.0]], 48, false),
            ),
            post: Part::new(m, lathe(&[[0.0, 0.40], [0.11, 0.40], [0.11, 0.40], [0.12, 0.26]], 32, false)),
            gimbal: Part::new(m, mesh::rounded_box([0.30, 0.20, 0.32], 0.04, 3)),
            arm_tube: Part::new(m, arm_tube()),
            weight: Part::new(m, knob(0.17, 0.32)),
            headshell: Part::new(m, mesh::rounded_box([0.19, 0.035, 0.50], 0.012, 2)),
            cart: Part::new(m, mesh::rounded_box([0.17, 0.19, 0.27], 0.02, 2)),
            guard: Part::new(m, mesh::rounded_box([0.14, 0.05, 0.10], 0.015, 2)),
            lift: Part::new(
                m,
                mesh::tube(&[[0.0; 3], [0.12, 0.02, 0.02], [0.2, 0.07, 0.0], [0.23, 0.12, -0.03]], &[0.012; 4], 8),
            ),
            collar: Part::new(m, knob(0.062, 0.13)),
            rest_post: Part::new(m, lathe(&[[0.0, 0.36], [0.035, 0.36], [0.035, 0.36], [0.04, 0.0]], 20, false)),
            rest_cradle: Part::new(m, mesh::rounded_box([0.14, 0.06, 0.07], 0.02, 2)),
            cue_lever: Part::new(m, mesh::rounded_box([0.05, 0.05, 0.30], 0.02, 2)),
            adapter: Part::new(m, lathe(&[[0.0, 0.035], [0.21, 0.035], [0.22, 0.02], [0.22, 0.0]], 48, false)),
            hinge: Part::new(m, mesh::rounded_box([0.42, 0.14, 0.13], 0.03, 2)),
            knob: Part::new(m, knob(0.085, 0.17)),
        }
    }
}

fn direction() -> V3 {
    norm([0.33, 0., 0.944])
}
fn connector() -> V3 {
    sub([0., 0., 2.30], mul(direction(), 0.44))
}
fn arm_tube() -> MeshData {
    let end = connector();
    let pts: Vec<_> = (0..24)
        .map(|i| {
            let u = i as f32 / 23.;
            [end[0] * u - 0.16 * (PI * u).sin() + 0.07 * (2. * PI * u).sin(), 0., -0.62 + (end[2] + 0.62) * u]
        })
        .collect();
    mesh::tube(&pts, &[0.042; 24], 16)
}

#[derive(Clone, Default)]
struct Record {
    turn: f32,
    rows: [f32; 4],
    groove: f32,
    label: usize,
    pitch: f32,
}
impl Record {
    fn spin(&mut self, i: usize, bpm: f32, dt: f32, hidden: bool) {
        if self.groove == 0.0 {
            self.label = i;
            self.groove = [1.30, 1.12][i];
        }
        // Neither arm lifts during a mix. Only replace a spent side while
        // the other deck has the close-up.
        if hidden && self.groove < 0.8 {
            self.groove = 1.44;
            self.label = (self.label + 2) % 4;
        }
        let want = (bpm / [124., 126.][i] - 1.).clamp(-0.08, 0.08);
        self.pitch = follow(self.pitch, want, 12., 12., dt);
        let rpm = 100. / 3.;
        let rate = rpm / 60. * (1. + self.pitch);
        self.turn = (self.turn + rate * dt).fract();
        self.groove = (self.groove - rate * dt * 0.0016).max(0.72);
        // Under the illuminator only the difference from each row's
        // calibration is visible. The matching row stands absolutely still.
        for k in 0..4 {
            let drift = [180., 216., 133., 160.][k] * rpm / 60. * (self.pitch - [0.066, 0.033, 0., -0.033][k]);
            self.rows[k] = (self.rows[k] + dt * drift).rem_euclid(1.);
        }
    }
}

fn tt(i: usize, x: f32, z: f32, y: f32) -> V3 {
    panel([if i == 0 { -4.03 } else { 4.03 }, 1.27, -0.305], x - 226.5, z - 176.5, y)
}

impl Parts {
    fn deck(&self, out: &mut Frame, i: usize, d: &Record, leds: f32, strobe: f32) -> V3 {
        let at = |x, z, y| tt(i, x, z, y);
        self.tt_plate.print(out, Xf::t(at(226.5, 176.5, -7.5)), Finish([0.03, 0.03, 0.032], 0.6, 0.4, 0.), 1.);
        self.tt_body.at(out, at(226.5, 176.5, -50.), RUBBER);
        for z in [45., 308.] {
            for x in [45., 408.] {
                self.foot.knurl(out, Xf::t(at(x, z, -85.)), BLACK, 100.);
            }
        }
        let c = at(176., 184., 0.);
        let spin = Xf::tr(c, euler(0., d.turn * 360., 0.));
        self.platter.draw(out, spin, DARK);
        out.g[24 + i] = d.rows;
        self.band.mode(out, spin, [2., i as f32, strobe, 0.], [0.; 4]);
        self.slip.print(out, spin, Finish([0.02, 0.02, 0.021], 0., 0.95, 0.), 4.);
        self.record.mode(out, spin, [1., d.label as f32, i as f32, 0.], [0.; 4]);
        self.spindle.at(out, c, CHROME);
        self.power_body.at(out, at(26., 72., 0.), ALU);
        self.power_cap.knurl(out, Xf::tr(at(26., 72., 26.), euler(0., 40., 0.)), BLACK, 0.13);
        self.start.print(out, Xf::t(at(34.5, 26.5, 2.)), Finish([0.55, 0.56, 0.58], 1., 0.35, 0.), 3.);
        for x in [72.5, 97.5] {
            self.speed.at(out, at(x, 15., 1.5), ALU);
        }
        self.led_small.led(out, Xf::t(at(80., 15., 4.2)), [3., 0.15, 0.08], leds);
        self.target.at(out, at(262., 22., 0.), ALU);
        self.target_tip.led(out, Xf::t(at(262., 22., 0.)), [4., 3.9, 3.6], leds);
        let z = 127.5 - d.pitch * 100. * 167. / 16.;
        self.pitch_cap.at(out, at(412.5, z, 7.5), ALU);
        self.pitch_line.at(out, at(412.5, z, 15.1), CAP);
        self.led_small.led(
            out,
            Xf::tr(at(404., 127.5, 0.5), euler(0., 90., 0.)),
            [0.2, 3., 0.4],
            leds * if d.pitch.abs() < 0.0005 { 1. } else { 0.15 },
        );

        // Intersect the stylus arc with the current groove. Keep the head,
        // cartridge and shadow on the same rigid transform as the S arm.
        let pivot = at(375., 265., 0.);
        let to = sub(c, pivot);
        let dist = mesh::len(to);
        let phi = ((2.3 * 2.3 + dist * dist - d.groove * d.groove) / (2. * 2.3 * dist)).clamp(-1., 1.).acos();
        let (s, c) = (to[2].atan2(to[0]) + phi).sin_cos();
        let up = [0., 1., 0.];
        let arm = Xf::tr(at(375., 265., 40.), look_rotation([c, 0., s], up));
        let head = arm.then(&Xf::tr(connector(), look_rotation(direction(), up)));
        for (k, [x, y, z]) in [arm.t, head.t].into_iter().enumerate() {
            out.g[26 + 2 * i + k] = [x, y, z, 1.];
        }
        self.ring.knurl(out, Xf::t(pivot), BLACK, 100.);
        self.base_alu.at(out, pivot, ALU);
        self.post.at(out, pivot, DARK);
        self.gimbal.draw(out, arm.then(&Xf::t([0., 0.02, 0.])), DARK);
        self.arm_tube.draw(out, arm, CHROME);
        self.weight.knurl(out, arm.then(&Xf::tr([0., 0., -0.30], euler(-90., 0., 0.))), BLACK, 100.);
        self.collar.draw(out, head.then(&Xf::tr([0., 0., -0.05], euler(90., 0., 0.))), ALU);
        self.headshell.draw(out, head.then(&Xf::t([0., -0.01, 0.27])), ALU);
        self.lift.draw(out, head.then(&Xf::t([0.09, -0.01, 0.20])), ALU);
        self.cart.draw(out, head.then(&Xf::t([0., -0.125, 0.32])), Finish([0.02, 0.02, 0.022], 0., 0.3, 0.));
        self.guard.draw(out, head.then(&Xf::t([0., -0.20, 0.41])), Finish([0.95, 0.38, 0.04], 0., 0.35, 0.));
        self.rest_post.at(out, at(392., 197., 0.), DARK);
        self.rest_cradle.draw(out, Xf::tr(at(392., 197., 37.), euler(0., 14., 0.)), CAP);
        self.cue_lever.draw(out, Xf::tr(at(436., 262., 22.), euler(-12., 0., 0.)), ALU);
        self.knob.knurl(out, Xf::trs(at(412., 232., 0.), euler(0., -30., 0.), [1.3, 0.6, 1.3]), BLACK, 0.085);
        self.adapter.at(out, at(36., 326., 0.), ALU);
        for x in [70., 330.] {
            self.hinge.at(out, at(x, 352., 2.), CAP);
        }
        arm.point([0., -0.25, 2.30])
    }
}
#[derive(Clone, Default)]
pub struct Decks {
    parts: Parts,
    booth: Booth,
    mixer: Mixer,
    records: [Record; 2],
}
impl Show for Decks {
    fn shader(&self) -> &'static str {
        "booth.wgsl"
    }
    fn geometry(&self) -> Geometry {
        Geometry::Instanced
    }
    fn screens(&self) -> &'static [Screen] {
        &[Screen::Sky]
    }
    fn images(&self) -> &'static [Map] {
        &[
            Map::TTPlate,
            Map::MixPanel,
            Map::FxScreen,
            Map::StartBtn,
            Map::Slipmat,
            Map::Label0,
            Map::Label1,
            Map::Label2,
            Map::Label3,
        ]
    }
    fn mesh_map_slots(&self) -> usize {
        9
    }
    fn params(&self) -> Vec<ParamDef> {
        Booth::params(Some(super::stage::param("strobe", "Strobe glow", 0., 2., 1.)))
    }
    fn set_params(&mut self, v: &[f32]) {
        self.booth.set(v);
    }
    fn build(&mut self) -> Vec<MeshData> {
        let mut m = Vec::new();
        self.build_station(&mut m);
        m
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        let dt = dt.clamp(0.0001, 0.05);
        self.booth.frame(rx, pal, out);
        let leds = self.booth.leds;
        let drift = self.booth.drift;
        let mc = Mix::at(rx);
        self.mixer.draw(out, rx, mc, dt, leds);
        let (shot, deck, u, sw) = self.booth.shot(mc, false);
        let mut stylus = [0.; 3];
        for (i, d) in self.records.iter_mut().enumerate() {
            let hidden = i != deck && matches!(shot, 1 | 2 | 4 | 5 | 6);
            d.spin(i, rx.bpm.clamp(60., 200.), dt, hidden);
            let tip = self.parts.deck(out, i, d, leds, self.booth.extra);
            if i == deck {
                stylus = tip;
            }
        }
        let centre = tt(deck, 176., 184., 0.);
        let (look, offset) = match shot {
            1 | 4 => {
                let look = lerp3(stylus, tt(deck, 375., 265., 30.), 0.35);
                (look, sub(add(stylus, [-1.75 - 0.25 * sw, 0.55, -0.85 + 0.15 * sw]), look))
            }
            2 | 5 => {
                // Follow the signal from the record across to the live strip.
                let look = lerp3(centre, [0., 1.1, 0.45], 0.47);
                (look, [0.38 * sw, 4.05, -1.85])
            }
            3 | 7 => mixer_shot(shot == 7, sw),
            6 => {
                let rim = add(centre, mul(norm(sub(tt(deck, 26., 72., 0.), centre)), 1.66));
                (add(rim, [0.2, 0., 0.15]), [0.25 + 0.15 * sw, 0.38, -1.30])
            }
            _ => ([0., 1.1, -0.42], [0.43 * sw, 7.15, -5.55 + 0.28 * u * drift]),
        };
        self.booth.camera(out, look, offset, if shot == 6 { 1.62 } else { 1.92 });
    }
}

impl Decks {
    /// Share the complete deck and DJM meshes between stations. The stage
    /// supplies its own camera, lighting and scratch angles (radians).
    pub(super) fn build_station(&mut self, meshes: &mut Vec<MeshData>) {
        self.booth.build(meshes);
        self.mixer.build(meshes);
        self.parts = Parts::build(meshes);
    }

    pub(super) fn reset_station(&mut self) {
        self.mixer.reset();
    }

    pub(super) fn station(&mut self, out: &mut Frame, rx: &Rx, dt: f32, angles: [f32; 2], cross: f32) {
        self.booth.table(out);
        self.mixer.perform(out, rx, Mix::at(rx), dt, 1., Some(cross));
        for (i, angle) in angles.into_iter().enumerate() {
            let record = Record { turn: angle / (2. * PI), groove: 1.18, label: i, ..Default::default() };
            self.parts.deck(out, i, &record, 1., 1.);
        }
    }
}
