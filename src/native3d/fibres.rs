//! HqFibre's 320 by 220 lawn. Only gusts and ring fronts live on the CPU.

use std::f32::consts::TAU;

use super::lit::smooth01;
use super::mesh::MeshData;
use super::rx::{ClkAcc, Rx};
use super::show::{Frame, Geometry, Pal, Show};
use super::stage::{self, Shots, param};
use crate::showparams::ParamDef;

pub struct Fibres {
    shots: Shots,
    clock: ClkAcc,
    gusts: [[f32; 3]; 4],
    kicks: [[f32; 2]; 4],
    rings: [[f32; 2]; 4],
    last_bass: f32,
    since_gust: f32,
    wind: f32,
    glow: f32,
    width: f32,
    drift: f32,
    zoom: f32,
}

impl Default for Fibres {
    fn default() -> Self {
        Self {
            shots: Default::default(),
            clock: Default::default(),
            gusts: Default::default(),
            kicks: [[1.0, 0.0]; 4],
            rings: Default::default(),
            last_bass: Default::default(),
            since_gust: 10.0,
            wind: 1.0,
            glow: 1.0,
            width: 1.0,
            drift: 1.0,
            zoom: 1.0,
        }
    }
}

impl Show for Fibres {
    fn shader(&self) -> &'static str {
        "fibres.wgsl"
    }

    fn geometry(&self) -> Geometry {
        Geometry::Strips
    }

    fn params(&self) -> Vec<ParamDef> {
        vec![
            param("wind", "Wind", 0.0, 2.0, 1.0),
            param("glow", "Glow", 0.2, 2.0, 1.0),
            param("width", "Strand width", 0.5, 2.0, 1.0),
            param("drift", "Drift", 0.0, 2.0, 1.0),
            param("zoom", "Camera distance", 0.5, 2.0, 1.0),
        ]
    }

    fn set_params(&mut self, v: &[f32]) {
        if let [wind, glow, width, drift, zoom] = *v {
            self.wind = wind;
            self.glow = glow;
            self.width = width;
            self.drift = drift;
            self.zoom = zoom;
        }
    }

    fn build(&mut self) -> Vec<MeshData> {
        Vec::new()
    }

    fn cut_in(&mut self) {
        self.shots = Shots::default();
        self.gusts = [[0.0; 3]; 4];
        self.kicks = [[1.0, 0.0]; 4];
        self.rings = [[0.0; 2]; 4];
        self.last_bass = 0.0;
        self.since_gust = 10.0;
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        let b = rx.beat_s;
        out.cam = self.shots.camera(b, dt, self.zoom, self.drift, |shot, sw| match shot {
            0 => ([2.0 * sw, 3.1, -13.0], [0.0, 0.0, 6.0], 0.96),
            1 => ([2.0 * sw, 12.0, -9.0], [0.0, 0.0, 8.0], 0.8),
            2 => ([-27.0, 4.3, 4.0 + 2.0 * sw], [0.0, 0.0, 10.0], 0.98),
            _ => ([7.0 + sw, 3.8, -13.0], [-1.0, 0.0, 7.0], 0.96),
        });
        // Keep the low shots clear of the floor even at the wide end.
        out.cam.pos[1] = out.cam.pos[1].max(3.0);
        let kick = rx.kick_onset && rx.calm < 0.5;
        let swell = rx.bass_fast > 0.6 && self.last_bass <= 0.6;
        self.last_bass = rx.bass_fast;
        self.since_gust += dt;
        // A front needs time to cross the centre before its slot turns
        // over. Every kick can still start its own local ripple.
        if (kick || swell || rx.dropped) && self.since_gust > (30.0 / rx.bpm.max(60.0)).max(0.65) {
            self.since_gust = 0.0;
            self.gusts.rotate_right(1);
            self.gusts[0] = [0.0, 0.35 + 0.45 * rx.bass_fast + 0.5 * rx.impact, 2.2 + 1.5 * rx.bass_fast];
        }
        if kick {
            self.rings.rotate_right(1);
            self.rings[0] = [0.0, 0.25 + 0.35 * rx.kick];
        }
        // The slow fronts enter at the back and take seconds to cross.
        // Send a separate gust from the foreground on *every* onset.
        // Track the eased attack before letting the crest travel alone.
        if rx.kick_onset {
            self.kicks.rotate_right(1);
            self.kicks[0] = [0.0, rx.kick];
        }
        // Pack by component so the shader evaluates four Gaussians at once.
        for i in 0..4 {
            let g = &mut self.gusts[i];
            g[0] = (g[0] + dt).min(5.0);
            let age = g[0];
            out.g[20][i] = -32.0 + age * 14.0;
            out.g[21][i] = self.wind * g[1] * smooth01(age / 0.3) * (-age * 0.35).exp() * smooth01((2.6 - age) / 0.5);
            out.g[22][i] = 1.0 / g[2].max(0.1);
            let ring = &mut self.rings[i];
            ring[0] = (ring[0] + dt).min(4.0);
            let age = ring[0];
            out.g[23][i] = age * 6.0;
            out.g[24][i] =
                self.wind * ring[1] * (-age * 1.1).exp() * smooth01(age / 0.12) * smooth01((2.0 - age) / 0.4);
            let front = &mut self.kicks[i];
            if front[0] < 0.1 {
                front[1] = front[1].max(rx.kick);
            }
            front[0] = (front[0] + dt).min(1.0);
            let age = front[0];
            out.g[25][i] = -5.0 + 95.0 * age;
            out.g[26][i] = self.wind * front[1] * smooth01(age / 0.065) * smooth01((0.48 - age) / 0.18);
        }
        let angle = TAU * 0.25 + 0.7 * (b * TAU / 128.0).sin();
        let t = self.clock.step(rx.clk, 0.9 * (1.0 - 0.4 * rx.calm));
        out.g[0] = [t, b / 512.0, 0.0035 * self.width, 0.03 * self.width.sqrt()];
        out.g[1] = [angle.cos(), -angle.sin(), 1.8 * self.glow * rx.gain(0.85, 1.2), 0.0];
        for i in 0..32 {
            out.g[12 + i / 4][i % 4] = rx.spec[i];
        }
        stage::haze(out, rx, pal, 0, []);
        out.mirror_floor(0.0, 90.0, 0.0);
        // The tip and ribbon share one strip, joined by degenerate
        // triangles. No CPU strand upload or second pass over the field.
        out.strips(14, 320 * 220, [0.0; 4], true);
        out.strips(4, 1, [1.0, 0.15, 0.03, 14.0], true);
    }
}
