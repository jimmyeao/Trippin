//! Three harmonograph pens. Blend positions across changes so a long-running phase can't whirl through the frequency gap.

use super::mesh::MeshData;
use super::mesh::{self, V3, add, mul};
use super::ribbon::{Point, Ribbons};
use super::rx::ClkAcc;
use super::rx::Rx;
use super::show::CamRig;
use super::show::Draw;
use super::show::{Frame, Pal, Screen, Show};
use super::stage::param;
use super::stage::{self, BeamStyle, BeatClock};
use super::xf::m3_apply;
use crate::showparams::ParamDef;
use std::f32::consts::TAU;

const RATIOS: [V3; 6] = [[2., 3., 5.], [3., 4., 5.], [3., 5., 7.], [2., 5., 3.], [4., 5., 3.], [5., 6., 4.]];
pub struct Pendulum {
    tubes: Ribbons,
    spin: ClkAcc,
    clock: ClkAcc,
    high: ClkAcc,
    beats: BeatClock,
    rig: CamRig,
    sizeamt: f32,
    trail: f32,
    thick: f32,
    spinamt: f32,
    hue: f32,
    zoom: f32,
}
impl Default for Pendulum {
    fn default() -> Self {
        Self {
            tubes: Default::default(),
            spin: Default::default(),
            clock: Default::default(),
            high: Default::default(),
            beats: Default::default(),
            rig: Default::default(),
            sizeamt: 1.0,
            trail: 1.0,
            thick: 1.0,
            spinamt: 1.0,
            hue: 0.0,
            zoom: 1.0,
        }
    }
}
impl Show for Pendulum {
    fn shader(&self) -> &'static str {
        "pendulum.wgsl"
    }

    fn screens(&self) -> &'static [Screen] {
        &[Screen::Sky]
    }

    fn params(&self) -> Vec<ParamDef> {
        vec![
            param("sizeamt", "Size", 0.5, 2.0, 1.0),
            param("trail", "Trail length", 0.3, 2.0, 1.0),
            param("thick", "Thickness", 0.3, 2.5, 1.0),
            param("spinamt", "Spin", 0.0, 3.0, 1.0),
            param("hue", "Colour", 0.0, 1.0, 0.0),
            param("zoom", "Camera distance", 0.5, 2.0, 1.0),
        ]
    }
    fn set_params(&mut self, v: &[f32]) {
        if let [sizeamt, trail, thick, spinamt, hue, zoom] = *v {
            self.sizeamt = sizeamt;
            self.trail = trail;
            self.thick = thick;
            self.spinamt = spinamt;
            self.hue = hue;
            self.zoom = zoom;
        }
    }
    fn build(&mut self) -> Vec<MeshData> {
        vec![self.tubes.mesh(3, 260, 8)]
    }
    fn dynamic_mesh(&self) -> Option<(usize, &[mesh::Vertex])> {
        Some((0, &self.tubes.vertices))
    }
    fn cut_in(&mut self) {
        self.rig.snap();
        self.beats = BeatClock::default();
    }
    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        super::scenery::globals(rx, pal, out);
        let beat = self.beats.step(rx.beat_s);
        let form = (beat / 32.0).floor().rem_euclid(6.0) as usize % 6;
        let mix = super::lit::smooth01(beat.rem_euclid(32.0));
        let phase = beat * TAU / 64.0;
        let t = self.clock.step(rx.clk, 1.0);
        let high = self.high.step(rx.clk_high, 1.0);
        let turn =
            super::xf::euler(0.0, 0.4 * self.spin.step(rx.clk, self.spinamt) + 40.0 * self.spinamt * phase.sin(), 0.0);
        let size = self.sizeamt * (1.0 - 0.4 * rx.tension) * (1.0 + 0.25 * rx.impact);
        let want = stage::kit_pose(rx, 38.0, 12.0, 0.9, 0.12);
        out.cam = stage::orbit(&mut self.rig, rx, dt, want, 12.0, self.zoom, 10.0 + 21.0 * self.sizeamt);
        let gain = rx.gain(0.7, 1.4);
        out.g[0] = [t, gain, 0.0, 0.0];
        self.tubes.begin();
        for tr in 0..3 {
            let j = tr as f32;
            let ph = j * 2.1;
            let hue = self.hue + j * 0.28;
            let mut head = [0.0; 3];
            self.tubes.curve(|u| {
                let time = t * 0.12 - (1.0 - u) * 5.2 * self.trail;
                let pos = |[a, b, c]: V3| {
                    [
                        (7.0 + 5.0 * rx.bass_fast) * (a * time + ph).sin(),
                        (6.0 + 5.0 * rx.mid_fast) * (b * time + ph * 1.7 + 1.1).sin(),
                        (7.0 + 4.0 * rx.mh_fast) * (c * time + ph * 0.6).sin(),
                    ]
                };
                let mut p = mesh::lerp3(pos(RATIOS[(form + 5) % 6]), pos(RATIOS[form]), mix);
                p[1] += 0.5 * rx.high_fast * (u * 40.0 + high * 0.5).sin();
                head = add([0.0, 12.0, 0.0], m3_apply(&turn, mul(p, size)));
                let taper = u.powf(0.8);
                Point {
                    pos: head,
                    radius: (0.05 + 0.36 * taper * (1.0 + 0.7 * rx.kick)) * self.thick,
                    hue: hue + 0.1 + u * 0.3,
                    light: (0.15 + 1.5 * taper * taper) * (0.7 + 0.6 * rx.spec_at(u * 0.8 + j * 0.06)),
                }
            });
            out.glow(head, 1.6 + 1.4 * rx.kick, mul(pal.hue(hue + 0.3), gain * (0.9 + 0.9 * rx.lum)));
            for sign in [-1.0, 1.0] {
                stage::beam(
                    out,
                    [sign * (j - 1.0) * 8.0, 34.0, -sign * 6.0],
                    head,
                    0.04,
                    pal.hue(hue + 0.1),
                    gain * 0.18,
                    BeamStyle { core: 30.0, smoke: 0.2, hot: 0.3, ..Default::default() },
                );
            }
        }
        out.draws.push(Draw { add: true, ..Draw::at(0, [0.0; 3], [0.0; 4]) });
        out.mirror_floor(0.0, 110.0, 0.25);
    }
}
