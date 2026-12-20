//! Eight spectrum waves, four kick fronts and the distant searchlights of OceanShow.

use super::mesh::MeshData;
use super::mesh::{self, add};
use super::rx::ClkAcc;
use super::rx::Rx;
use super::show::Draw;
use super::show::{Frame, Pal, Screen, Show};
use super::stage::param;
use super::stage::{self, BeamStyle};
use crate::showparams::ParamDef;
use std::f32::consts::TAU;

pub struct Ocean {
    clock: ClkAcc,
    ages: [f32; 4],
    waves: f32,
    swell: f32,
    searchlights: f32,
    skyhue: f32,
    sway: f32,
    zoom: f32,
}
impl Default for Ocean {
    fn default() -> Self {
        Self {
            clock: Default::default(),
            ages: [10.0; 4],
            waves: 1.0,
            swell: 1.0,
            searchlights: 1.0,
            skyhue: 0.55,
            sway: 1.0,
            zoom: 1.0,
        }
    }
}
impl Show for Ocean {
    fn shader(&self) -> &'static str {
        "ocean.wgsl"
    }

    fn screens(&self) -> &'static [Screen] {
        &[Screen::Sky]
    }

    fn params(&self) -> Vec<ParamDef> {
        vec![
            param("waves", "Wave height", 0.2, 2.5, 1.0),
            param("swell", "Swell", 0.3, 2.0, 1.0),
            param("searchlights", "Searchlights", 0.0, 2.0, 1.0),
            param("skyhue", "Sky colour", 0.0, 1.0, 0.55),
            param("sway", "Camera sway", 0.0, 2.0, 1.0),
            param("zoom", "Camera distance", 0.5, 2.0, 1.0),
        ]
    }
    fn set_params(&mut self, v: &[f32]) {
        if let [waves, swell, searchlights, skyhue, sway, zoom] = *v {
            self.waves = waves;
            self.swell = swell;
            self.searchlights = searchlights;
            self.skyhue = skyhue;
            self.sway = sway;
            self.zoom = zoom;
        }
    }
    fn build(&mut self) -> Vec<MeshData> {
        vec![mesh::grid(256, 256)]
    }

    fn cut_in(&mut self) {
        self.ages.fill(10.0);
    }
    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        super::scenery::globals(rx, pal, out);
        let t = self.clock.step(rx.clk, 1.0);
        let ph = rx.beat_s * TAU / 64.0;
        let sway = (ph * 0.5).sin() * self.sway;
        // Zoom the lens. Moving along the 100 m sightline would put
        // the low camera underneath a crest or behind the grid.
        out.cam = super::scenery::camera(
            [5.0 * sway, 7.0, 0.0],
            [2.0 * sway, 9.0, 100.0],
            1.0,
            (52.0 * self.zoom).clamp(34.0, 78.0),
        );
        let gain = rx.gain(0.5, 1.5);
        let amp = (1.2 + rx.bass_slow + 0.9 * rx.bass_fast + rx.impact) * (1.0 - 0.4 * rx.tension) * self.waves;
        out.g[0] = [self.skyhue + 0.08 * (ph * 0.5).sin(), gain, t, amp];
        for k in 0..8 {
            let j = k as f32;
            let a = (0.9 + 0.6 * ph.sin()) * self.swell + j * 0.62 * if k % 2 == 0 { 1.0 } else { -1.0 };
            let w = TAU * (1.0 + 1.55 * j) / 70.0;
            out.g[20 + k] = [
                a.cos() * w,
                a.sin() * w,
                t * 0.51 * w.sqrt(),
                amp * 0.55 / (1.0 + j * 0.9) * (0.3 + 1.7 * rx.spec_at((j + 0.5) / 8.0)),
            ];
        }
        if rx.kick_onset || rx.dropped {
            self.ages.rotate_right(1);
            self.ages[0] = 0.0;
        }
        for i in 0..4 {
            self.ages[i] += dt;
            let age = self.ages[i];
            out.g[28][i] = age * 14.0;
            out.g[29][i] = super::lit::smooth01(age / 0.12) * (-age * 1.25).exp() * amp;
            let side = if i < 2 { -1.0 } else { 1.0 };
            let p = [side * (50.0 + 20.0 * (i % 2) as f32), 0.5, 240.0];
            let sweep = (ph * 0.5 + i as f32 * 1.4).sin() * 30.0 * (1.0 + 0.4 * rx.high_fast);
            stage::beam(
                out,
                p,
                add(p, [sweep - side * 30.0, 130.0, -10.0]),
                0.25,
                pal.hue(self.skyhue - 0.05 + i as f32 * 0.08),
                gain * (0.4 + 0.8 * rx.mid_fast) * self.searchlights,
                BeamStyle { spread: 0.02, core: 10.0, smoke: 0.7, fade: 0.5, hot: 0.2 },
            );
        }
        out.draws.push(Draw::at(0, [0.0; 3], [0.0; 4]));
    }
}
