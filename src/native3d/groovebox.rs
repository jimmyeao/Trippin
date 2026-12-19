//! The eleven columns and key pitch follow the printed 500 x 300 mm panel.
use super::booth::Booth;
use super::gear_mesh::*;
use super::lit::smooth01;
use super::maps::Map;
use super::mesh::{self, MeshData, V3};
use super::rx::{Rx, follow};
use super::show::{Frame, Geometry, Pal, Screen, Show};
use super::xf::Xf;
use crate::showparams::ParamDef;
use std::f32::consts::{PI, TAU};

#[derive(Default)]
struct Parts {
    body: Part,
    cheek: Part,
    key: Part,
    led: Part,
    knob_s: Part,
    knob_l: Part,
    start: Part,
    tap: Part,
}
impl Parts {
    fn build(m: &mut Vec<MeshData>) -> Self {
        Self {
            body: Part::new(m, mesh::rounded_box([5.0, 0.7, 3.0], 0.04, 3)),
            cheek: Part::new(m, mesh::rounded_box([0.20, 0.86, 3.06], 0.05, 3)),
            key: Part::new(m, mesh::rounded_box([0.22, 0.09, 0.34], 0.03, 3)),
            led: Part::new(
                m,
                lathe(&[[0.0, 0.035], [0.02, 0.03], [0.025, 0.015], [0.025, 0.015], [0.025, 0.0]], 16, false),
            ),
            knob_s: Part::new(m, knob(0.085, 0.16)),
            knob_l: Part::new(m, knob(0.13, 0.20)),
            start: Part::new(m, mesh::rounded_box([0.34, 0.10, 0.34], 0.04, 3)),
            tap: Part::new(m, mesh::rounded_box([0.26, 0.07, 0.13], 0.03, 2)),
        }
    }
}

fn dm(x: f32, z: f32, y: f32) -> V3 {
    panel([0., 0.72, -0.4], x - 250., z - 150., y)
}
// Each bit is a sixteenth, starting with the downbeat at bit zero.
const PAT: [u16; 11] = [0x1111, 0x1010, 0x0800, 0x2000, 0xc000, 0x0408, 0x1010, 0x5555, 0x4444, 1, 0xaaaa];
const ORDER: [usize; 11] = [0, 1, 7, 8, 6, 2, 3, 4, 5, 9, 10];
const KEYS: [V3; 4] = [[0.55, 0.05, 0.035], [0.8, 0.33, 0.04], [0.82, 0.66, 0.08], [0.74, 0.72, 0.64]];
#[derive(Default)]
pub struct Groovebox {
    parts: Parts,
    booth: Booth,
    beat: super::stage::BeatClock,
    bass: f32,
    high: f32,
    bd: f32,
    selector: Option<f32>,
}
impl Show for Groovebox {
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
        &[Map::DrumPlate]
    }
    fn mesh_map_slots(&self) -> usize {
        9
    }
    fn params(&self) -> Vec<ParamDef> {
        Booth::params(None)
    }
    fn set_params(&mut self, v: &[f32]) {
        self.booth.set(v);
    }
    fn build(&mut self) -> Vec<MeshData> {
        let mut m = Vec::new();
        self.booth.build(&mut m);
        self.parts = Parts::build(&mut m);
        m
    }
    fn cut_in(&mut self) {
        self.beat = Default::default();
        self.selector = None;
    }
    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        let dt = dt.clamp(0.0001, 0.05);
        self.booth.frame(rx, pal, out);
        let leds = self.booth.leds;
        let drift = self.booth.drift;

        let b = self.beat.step(rx.beat_s);
        let step = (b * 4.).floor().rem_euclid(16.) as usize;
        let inst = ORDER[(b / 16.).floor().rem_euclid(11.) as usize];
        let target = inst as f32 / 10.;
        let select = follow(self.selector.unwrap_or(target), target, 8., 8., dt);
        self.selector = Some(select);
        self.bass = follow(self.bass, rx.bass_fast, 14., 3.5, dt);
        self.high = follow(self.high, rx.high_fast, 14., 3.5, dt);
        self.bd = follow(self.bd, if rx.calm > 0.5 { 0.08 } else { 0.85 }, 3., 3., dt);
        let m = &self.parts;
        m.body.print(out, Xf::t(dm(250., 150., -35.)), Finish([0.035, 0.035, 0.038], 0.3, 0.45, 0.), 1.);
        for x in [-10., 510.] {
            m.cheek.at(out, dm(x, 150., -33.), Finish([0.16, 0.075, 0.035], 0., 0.42, 0.3));
        }
        for (i, count) in [3, 3, 3, 3, 3, 1, 1, 2, 2, 2, 2].into_iter().enumerate() {
            for k in 0..count {
                let v = match (i, k) {
                    (0, 0) => self.bd,
                    (_, 0) => 0.7,
                    (0, 2) => 0.35 + 0.5 * self.bass,
                    (1, 2) => 0.3 + 0.6 * rx.tension,
                    (7 | 8, 1) => 0.3 + 0.55 * self.high,
                    (2..=4, 1) => 0.5 + 0.25 * (b * TAU / 128.).sin() * (i as f32 - 3.),
                    _ => 0.6,
                };
                m.knob_s.dial(out, dm(82. + 38. * i as f32, 228. - 46. * k as f32, 0.), SILVER, 0.085, 2. * v - 1.);
            }
        }
        m.knob_l.dial(out, dm(32., 228., 0.), BLACK, 0.13, (rx.bpm - 130.) / 70.);
        m.knob_s.dial(out, dm(32., 170., 0.), BLACK, 0.085, 0.5);
        m.knob_s.dial(out, dm(32., 120., 0.), BLACK, 0.085, 2. * select - 1.);
        m.start.button(out, Xf::t(dm(32., 44., 2.)), [0.6, 0.04, 0.03], 0.4, [2.5, 0.15, 0.08], 0.4 * leds);
        m.tap.led(
            out,
            Xf::t(dm(32., 79., 1.)),
            [2.5, 1.2, 0.2],
            leds * if b.rem_euclid(1.) < 0.2 { 0.8 } else { 0.05 },
        );
        for i in 0..16 {
            let x = 82. + 25.6 * i as f32;
            let hit = PAT[inst] & (1 << i) != 0;
            // A short mechanical stroke, in phase even on the first frame of a shot.
            let u = (4. * b).rem_euclid(1.);
            let press = if hit && i == step { smooth01(u * 5.) * (1. - smooth01((u - 0.2) / 0.8)) } else { 0. };
            m.key.at(out, dm(x, 39., 3. - 3.5 * press), Finish(KEYS[i / 4], 0., 0.42, 0.));
            let on = if i == step {
                1.
            } else if hit {
                0.35
            } else {
                0.02
            };
            m.led.button(out, Xf::t(dm(x, 66., 0.)), [0.12, 0.02, 0.02], 0.3, [3.5, 0.2, 0.12], on * leds);
        }
        let sw = -(b.rem_euclid(32.) * PI / 32.).cos() * drift;
        let (look, offset) = match (b / 32.).floor().rem_euclid(5.) as usize {
            1 => (dm(250. + 120. * sw, 50., 0.), [-1.6, 0.5, -1.7]),
            2 => (dm(120., 200., 0.), [0.9 + 0.4 * sw, 1.3, -1.6]),
            3 => (dm(50., 150., 0.), [1. + 0.3 * sw, 1.4, -1.5]),
            4 => (dm(330., 160., 0.), [0.6 * sw, 3., -1.4]),
            _ => (dm(250., 150., 0.), [sw * 1.2, 3.4, -5.2]),
        };
        self.booth.camera(out, look, offset, 1.15);
    }
}
