//! Tidal Cathedral. The paired vaults and feet stay rigid while the translucent sails breathe.

use super::mesh::MeshData;
use super::mesh::{self, V3, lerp3};
use super::rx::ClkAcc;
use super::rx::Rx;
use super::show::Draw;
use super::show::{Frame, Pal, Screen, Show};
use super::stage::param;
use super::stage::{self, BeamStyle, BeatClock};
use crate::showparams::ParamDef;
use std::f32::consts::TAU;

fn target(form: usize, row: f32, side: f32, scan: f32, lift: f32) -> V3 {
    let z = row * 24.0;
    match form {
        0 => [-side * (4.0 + row * 1.5) + scan, 31.0 + row + lift, z + 22.0],
        1 => [side * (9.0 + row) + scan * 1.8, 42.0 + lift, z + 30.0],
        2 => [side * row * 1.2 + scan * 0.45, 25.0 + row * 2.0 + lift, 92.0],
        _ => [side * (2.0 + row) + scan, 37.0 + lift, z + 12.0],
    }
}
pub struct TidalCathedral {
    clock: ClkAcc,
    current: ClkAcc,
    beats: BeatClock,
    formbars: f32,
    scanamt: f32,
    beams: f32,
    beamhue: f32,
    sailswing: f32,
    kickpull: f32,
}
impl Default for TidalCathedral {
    fn default() -> Self {
        Self {
            clock: Default::default(),
            current: Default::default(),
            beats: Default::default(),
            formbars: 4.0,
            scanamt: 1.0,
            beams: 1.0,
            beamhue: 0.12,
            sailswing: 1.0,
            kickpull: 1.0,
        }
    }
}
impl Show for TidalCathedral {
    fn shader(&self) -> &'static str {
        "tidal_cathedral.wgsl"
    }

    fn screens(&self) -> &'static [Screen] {
        &[Screen::Sky, Screen::Add]
    }
    fn images(&self) -> &'static [super::maps::Map] {
        &[super::maps::Map::Rose]
    }
    fn params(&self) -> Vec<ParamDef> {
        vec![
            param("formbars", "Formation bars", 1.0, 16.0, 4.0),
            param("scanamt", "Beam scan", 0.0, 4.0, 1.0),
            param("beams", "Beams", 0.0, 4.0, 1.0),
            param("beamhue", "Beam colour", 0.0, 1.0, 0.12),
            param("sailswing", "Sail swing", 0.0, 2.0, 1.0),
            param("kickpull", "Kick pull", 0.0, 2.0, 1.0),
        ]
    }
    fn set_params(&mut self, v: &[f32]) {
        if let [formbars, scanamt, beams, beamhue, sailswing, kickpull] = *v {
            self.formbars = formbars;
            self.scanamt = scanamt;
            self.beams = beams;
            self.beamhue = beamhue;
            self.sailswing = sailswing;
            self.kickpull = kickpull;
        }
    }
    fn build(&mut self) -> Vec<MeshData> {
        let pts: Vec<_> = (0..=96)
            .map(|i| {
                let x = i as f32 / 48.0 - 1.0;
                [x * 18.0, 35.0 * (1.0 - x.abs()).powf(0.62), 0.0]
            })
            .collect();
        vec![
            mesh::tube(&pts, &[0.28; 97], 10),
            mesh::tube(&[[0.0, -0.18, 0.0], [0.0, 0.18, 0.0]], &[0.55; 2], 20),
            mesh::grid(36, 120),
            mesh::grid(112, 112),
        ]
    }
    fn alpha(&self) -> bool {
        true
    }
    fn cut_in(&mut self) {
        self.beats = BeatClock::default();
    }
    fn frame(&mut self, rx: &Rx, pal: &Pal, _dt: f32, out: &mut Frame) {
        super::scenery::globals(rx, pal, out);
        let beat = self.beats.step(rx.beat_s);
        let ph = beat * TAU / 128.0;
        let t = self.clock.step(rx.clk, 1.0);
        // Signed drift uses only the clock delta. Never change direction
        // by multiplying the accumulated distance by a phrase sine.
        let current = self.current.step(rx.clk, 0.4 * (ph + 0.7).sin());
        let a = t * 0.055;
        let eye = [ph.sin() * 1.8, 7.5 + 1.1 * (a * 0.6).sin(), -29.0 - 12.0 * a.cos()];
        out.cam = super::scenery::camera(eye, [ph.sin(), 11.0, eye[2] + 80.0], 1.0, 77.0);
        out.g[0] = [current, rx.kick, rx.energy, t];
        let period = 4.0 * self.formbars.round().max(1.0);
        let form = (beat / period).floor().rem_euclid(4.0) as usize % 4;
        let mix = super::lit::smooth01(beat.rem_euclid(period));
        // Sea first, then sail pairs from the rose towards the viewer.
        // The opaque pass picks out the ribs independent of this order.
        out.draws.push(Draw { add: true, ..Draw::at(3, [0.0; 3], [2.0, 0.0, 0.0, 0.0]) });
        for i in (0..8).rev() {
            let row = (i / 2) as f32;
            let bank = (i % 2) as f32;
            let j = i as f32;
            let side = bank * 2.0 - 1.0;
            let z = row * 24.0;
            out.draws.push(Draw::at(0, [0.0, -0.7, z + bank * 3.5 - 2.0], [0.0; 4]));
            out.draws.push(Draw::at(1, [side * 18.0, -0.65, z], [0.0; 4]));
            let p = [side * (12.0 + row % 2.0 * 2.5), -0.7, z + side * 1.5];
            out.draws.push(Draw {
                e: [
                    row * 1.72 + bank * 0.85,
                    0.31 + row * 0.08 + bank * 0.14,
                    (ph + j * 0.26).sin() * self.sailswing,
                    0.0,
                ],
                add: true,
                ..Draw::at(2, p, [1.0, side, 28.0 + row * 2.5 + bank * 3.0, 13.0 + row % 3.0 * 1.6])
            });
            let scan = ((t * 1.7 + j * 1.37).sin() * (2.5 + 6.5 * rx.energy)
                + (beat * TAU / 2.0 + j * 0.9).sin() * (1.2 + 2.2 * rx.kick))
                * self.scanamt;
            let lift = (t * 0.83 + j * 0.83).sin() * (1.5 + 4.0 * rx.energy);
            let aim = |f| target(f, row, side, scan, lift);
            let goal =
                lerp3(lerp3(aim((form + 3) % 4), aim(form), mix), [0.0, 26.0, 92.0], rx.kick * 0.3 * self.kickpull);
            let col = lerp3(pal.at(self.beamhue + j * 0.09), [0.06, 0.65, 0.85], 0.42);
            stage::beam(
                out,
                [side * 17.5, -0.3, z + 2.0],
                goal,
                0.09,
                col,
                (0.2 + 0.45 * rx.energy + 0.3 * rx.kick) * (1.0 - 0.6 * rx.calm) * self.beams,
                BeamStyle { spread: 0.004, core: 18.0, smoke: 0.78, fade: 0.84, hot: 0.08 },
            );
        }
    }
}
