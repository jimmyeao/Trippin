//! Three glass lamps. Each kick releases the lowest rising bubble in the next column.

use super::lit::h;
use super::mesh::MeshData;
use super::rx::Rx;
use super::rx::{ClkAcc, follow};
use super::scenery::{camera, vivid};
use super::show::{Frame, Pal, Screen, Show};
use super::stage::param;
use crate::showparams::ParamDef;
use std::f32::consts::{PI, TAU};

pub struct Lava {
    clock: ClkAcc,
    prev: Option<f32>,
    phase: [f32; 21],
    lift: [f32; 21],
    next: usize,
    heat_wave: f32,
    heat: f32,
    swell: f32,
    melt: f32,
    glow: f32,
    hue: f32,
    boost: f32,
    zoom: f32,
}
impl Default for Lava {
    fn default() -> Self {
        Self {
            clock: Default::default(),
            prev: None,
            phase: std::array::from_fn(|i| TAU * h(i as i32, 2)),
            lift: [0.0; 21],
            next: 0,
            heat_wave: 0.0,
            heat: 1.0,
            swell: 1.0,
            melt: 0.25,
            glow: 1.0,
            hue: 0.0,
            boost: 1.0,
            zoom: 1.0,
        }
    }
}
impl Show for Lava {
    fn shader(&self) -> &'static str {
        "lava.wgsl"
    }
    fn geometry(&self) -> super::show::Geometry {
        super::show::Geometry::Screen
    }
    fn screens(&self) -> &'static [Screen] {
        &[Screen::Sky]
    }

    fn params(&self) -> Vec<ParamDef> {
        vec![
            param("heat", "Heat", 0.2, 3.0, 1.0),
            param("swell", "Swell", 0.0, 2.0, 1.0),
            param("melt", "Melt", 0.0, 1.0, 0.25),
            param("glow", "Glow", 0.3, 2.5, 1.0),
            param("hue", "Wax colour", 0.0, 1.0, 0.0),
            param("boost", "Kick boost", 0.0, 2.0, 1.0),
            param("zoom", "Camera distance", 0.5, 2.0, 1.0),
        ]
    }
    fn set_params(&mut self, v: &[f32]) {
        if let [heat, swell, melt, glow, hue, boost, zoom] = *v {
            self.heat = heat;
            self.swell = swell;
            self.melt = melt;
            self.glow = glow;
            self.hue = hue;
            self.boost = boost;
            self.zoom = zoom;
        }
    }
    fn build(&mut self) -> Vec<MeshData> {
        Vec::new()
    }

    fn cut_in(&mut self) {
        self.prev = None;
        self.lift.fill(0.0);
        self.heat_wave = 0.0;
    }
    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        super::scenery::globals(rx, pal, out);
        let t = self.clock.step(rx.clk, 1.0);
        let dc = self.prev.replace(t).map_or(0.0, |old| (t - old).clamp(0.0, 0.3));
        if rx.kick_onset && rx.calm < 0.5 {
            let base = self.next * 7;
            self.next = (self.next + 1) % 3;
            let mut best = base;
            let mut high = -2.0;
            for i in base..base + 7 {
                let (s, c) = self.phase[i].sin_cos();
                if s > -0.2 && c > high {
                    best = i;
                    high = c;
                }
            }
            self.lift[best] = 2.5 * self.boost;
        }
        self.heat_wave = follow(self.heat_wave, rx.impact, 9.0, 0.32, dt);
        out.g[0] = [
            (self.melt + 0.6 * self.heat_wave).min(1.0),
            self.glow * (0.85 + 0.3 * rx.bass_fast),
            rx.gain(0.85, 1.2),
            0.0,
        ];
        for l in 0..3 {
            let height = if l == 1 { 1.85 } else { 1.6 };
            out.g[20 + l] = [(l as f32 - 1.0) * 2.3, 0.0, if l == 1 { -0.2 } else { 0.7 }, height];
            let [r, g, b] = vivid(pal.hue(self.hue + l as f32 * 0.33 + rx.beat_s / 1024.0), 0.8);
            out.g[23 + l] = [r, g, b, 0.0];
            for k in 0..7 {
                let i = l * 7 + k;
                self.lift[i] = (self.lift[i] - dt * 1.2).max(0.0);
                self.phase[i] += dc
                    * self.heat
                    * 0.22
                    * (0.55 + 0.6 * h(i as i32, 3))
                    * (1.0 + self.lift[i] + 1.2 * self.boost * rx.impact)
                    * (1.0 - 0.4 * rx.calm);
                let ph = self.phase[i];
                let y = 0.5 + (height - 0.42) * (0.5 - 0.5 * ph.cos());
                let radius = (0.08 + 0.08 * h(i as i32, 4))
                    * (1.0 + 0.35 * self.swell * rx.bass_fast)
                    * (1.0 + 0.5 * self.heat_wave);
                let room = (0.15 + 0.3 * (PI * ((y - 0.38) / height * 0.8 + 0.1)).sin() - radius).max(0.0) * 0.6;
                let a = ph * 0.37 + h(i as i32, 1) * TAU;
                out.g[26 + i] = [a.sin() * room, y, (1.3 * a).cos() * room, radius];
            }
        }
        let sway = (rx.beat_s * TAU / 256.0).sin();
        out.cam = camera([0.7 * sway, 1.3, -4.7], [0.2 * sway, 1.2, 0.3], self.zoom.max(0.87), 41.0);
    }
}
