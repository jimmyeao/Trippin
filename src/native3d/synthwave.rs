//! Bank down a fixed road between spectral ridges. Kicks send travelling packets along the side grid.

use super::mesh;
use super::mesh::MeshData;
use super::rx::Rx;
use super::scenery::Flight;
use super::show::Draw;
use super::show::{Frame, Pal, Screen, Show};
use super::stage::param;
use crate::showparams::ParamDef;
use std::f32::consts::TAU;

pub struct Synthwave {
    fly: Flight,
    fronts: [f32; 4],
    speed: f32,
    hills: f32,
    glow: f32,
    cell: f32,
    pulses: f32,
    sun: f32,
    bank: f32,
    zoom: f32,
}
impl Default for Synthwave {
    fn default() -> Self {
        Self {
            fly: Default::default(),
            fronts: [-100.0; 4],
            speed: 1.0,
            hills: 1.0,
            glow: 1.0,
            cell: 8.0,
            pulses: 1.0,
            sun: 1.0,
            bank: 1.0,
            zoom: 1.0,
        }
    }
}
impl Show for Synthwave {
    fn shader(&self) -> &'static str {
        "synthwave.wgsl"
    }

    fn screens(&self) -> &'static [Screen] {
        &[Screen::Sky]
    }
    fn images(&self) -> &'static [super::maps::Map] {
        &[super::maps::Map::Synth]
    }
    fn params(&self) -> Vec<ParamDef> {
        vec![
            // "speed" already belongs to the renderer's global clock.
            param("roadspeed", "Road speed", 0.2, 3.0, 1.0),
            param("hills", "Hills", 0.0, 2.5, 1.0),
            param("glow", "Grid glow", 0.2, 3.0, 1.0),
            param("cell", "Grid size", 4.0, 16.0, 8.0),
            param("pulses", "Pulses", 0.0, 2.0, 1.0),
            param("sun", "Sun glow", 0.3, 2.5, 1.0),
            param("bank", "Bank", 0.0, 2.0, 1.0),
            param("zoom", "Camera distance", 0.5, 2.0, 1.0),
        ]
    }
    fn set_params(&mut self, v: &[f32]) {
        if let [speed, hills, glow, cell, pulses, sun, bank, zoom] = *v {
            self.speed = speed;
            self.hills = hills;
            self.glow = glow;
            self.cell = cell;
            self.pulses = pulses;
            self.sun = sun;
            self.bank = bank;
            self.zoom = zoom;
        }
    }
    fn build(&mut self) -> Vec<MeshData> {
        vec![mesh::grid(300, 360)]
    }

    fn cut_in(&mut self) {
        self.fronts.fill(-100.0);
        self.fly = Flight::default();
    }
    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        super::scenery::globals(rx, pal, out);
        let ph = rx.beat_s * TAU / 128.0;
        let sway = ph.sin() * self.bank;
        let pos = [sway * 5.0, 3.2 + 0.8 * (ph * 0.5).sin(), 0.0];
        let (s, c) = (-4.0 * sway).to_radians().sin_cos();
        out.cam = super::scenery::camera(
            pos,
            mesh::add(pos, [4.0 * sway, 6.0, 120.0]),
            1.0,
            (52.0 * self.zoom).clamp(38.0, 72.0),
        );
        out.up = [-s, c, 0.0];
        let z = self.fly.step(rx, dt, 7.0 * self.speed, self.cell.min(9.0));
        // The travelling crease moves colour between the two rails.
        // Keep the sun's response in its silhouette, away from the road.
        if rx.kick_onset && rx.calm < 0.6 {
            self.fronts.rotate_right(1);
            self.fronts[0] = 240.0;
        }
        for p in &mut self.fronts {
            *p = (*p - dt * (rx.bpm * 1.1).max(160.0)).max(-100.0);
        }
        out.g[0] = [z, self.hills, self.glow, self.cell];
        out.g[1] = [self.pulses, self.sun, 0.85 + 0.25 * rx.energy, 1.0 + 0.055 * rx.kick];
        out.g[20] = self.fronts;
        // Broad foothills on either side of the sun. Average neighbouring
        // bins so a narrow peak can't pull up a single needle of terrain.
        for i in 0..16 {
            let x = i as f32 / 15.0;
            let band = 0.5 * rx.spec_at(x) + 0.25 * (rx.spec_at(x - 0.032) + rx.spec_at(x + 0.032));
            out.g[21 + i / 4][i % 4] = band;
        }
        out.draws.push(Draw::at(0, [0.0; 3], [0.0; 4]));
    }
}
