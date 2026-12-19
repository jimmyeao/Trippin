//! A curved wall of 32 motorised bars. The lenses share one quad mesh.
//! Each carries its neighbours’ levels for the soft spill between cells.

use std::f32::consts::TAU;

use super::gear::{self, Cycle, Material, Rings};
use super::lit::h;
use super::mesh::{self, MeshData, add, lerp3, mul};
use super::rx::{ClkAcc, Rx};
use super::show::{Draw, Frame, Geometry, Pal, Show};
use super::stage::{BeatClock, Shots, param};
use super::xf::{Xf, euler, m3_apply};
use crate::showparams::ParamDef;

pub struct PixelBars {
    shots: Shots,
    beats: BeatClock,
    travel: ClkAcc,
    cycle: Cycle,
    rings: Rings,
    from: [f32; 768],
    levels: [f32; 768],
    peaks: [f32; 32],
    pixels: f32,
    lean: f32,
    blinders: f32,
    haze_amt: f32,
    drift: f32,
    zoom: f32,
}

impl Default for PixelBars {
    fn default() -> Self {
        Self {
            shots: Default::default(),
            beats: Default::default(),
            travel: Default::default(),
            cycle: Default::default(),
            rings: Default::default(),
            from: [0.0; 768],
            levels: [0.0; 768],
            peaks: Default::default(),
            pixels: 1.0,
            lean: 1.0,
            blinders: 1.0,
            haze_amt: 1.0,
            drift: 1.0,
            zoom: 1.0,
        }
    }
}

impl Show for PixelBars {
    fn shader(&self) -> &'static str {
        "gear.wgsl"
    }

    fn geometry(&self) -> Geometry {
        Geometry::Instanced
    }

    fn params(&self) -> Vec<ParamDef> {
        vec![
            param("pixels", "Pixels", 0.2, 2.0, 1.0),
            param("lean", "Lean", 0.0, 2.0, 1.0),
            param("blinders", "Blinders", 0.0, 2.0, 1.0),
            param("hazeamt", "Haze", 0.0, 2.0, 1.0),
            param("drift", "Drift", 0.0, 2.0, 1.0),
            param("zoom", "Camera distance", 0.5, 2.0, 1.0),
        ]
    }

    fn set_params(&mut self, v: &[f32]) {
        if let [pixels, lean, blinders, haze_amt, drift, zoom] = *v {
            self.pixels = pixels;
            self.lean = lean;
            self.blinders = blinders;
            self.haze_amt = haze_amt;
            self.drift = drift;
            self.zoom = zoom;
        }
    }

    fn build(&mut self) -> Vec<MeshData> {
        vec![
            mesh::rounded_box([0.2, 2.28, 0.12], 0.02, 2),
            mesh::plane(0.16, 2.2 / 24.0),
            mesh::rounded_box([0.22, 0.12, 0.2], 0.02, 2),
            mesh::rounded_box([0.34, 1.2, 0.34], 0.02, 2),
            mesh::rounded_box([0.62, 0.34, 0.18], 0.03, 2),
            gear::lathe(&[[0.0, 0.02], [0.11, 0.01], [0.12, 0.0], [0.0, 0.0]], 20),
            gear::truss(18.0, 0.29),
            mesh::plane(120.0, 36.0),
        ]
    }

    fn cut_in(&mut self) {
        self.shots = Shots::default();
        self.beats = BeatClock::default();
        self.cycle = Cycle::default();
        self.rings = Rings::default();
        self.peaks.fill(0.0);
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        let b = self.beats.step(rx.beat_s);
        let c = self.travel.step(rx.clk, 1.0);
        out.cam = self.shots.camera(b, dt, self.zoom, self.drift, |shot, sw| match shot {
            0 => ([2.5 * sw, 1.8, -6.0], [0.0, 3.0, 5.5], 0.8),
            1 => ([-8.0, 2.6, -6.0 + sw], [2.0, 3.0, 6.0], 0.9),
            2 => ([5.5 + sw, 2.2, -4.5], [-1.5, 2.7, 6.0], 0.9),
            _ => ([1.5 * sw, 5.5, -6.0], [0.0, 2.7, 6.0], 0.8),
        });
        self.rings.step(rx, dt, 0.6, 0.4);
        let (form, changed, mix) = self.cycle.step(b, &[0, 1, 2, 3, 0, 4, 2, 1, 3, 4]);
        if changed {
            self.from = self.levels;
        }
        let gain = rx.gain(0.85, 1.2) * self.pixels;
        // Carry the palette across the same one-beat change as the chase.
        let hue = (b / 16.0).floor() * 0.21 + b / 1024.0;
        let colour = |t| lerp3(pal.hue(t - 0.21), pal.hue(t), mix);
        let ca = colour(hue);
        let cb = colour(hue + 0.18 + 0.2 * (b * TAU / 128.0).sin());
        let lean = self.lean * (6.0 + 10.0 * rx.bass_fast + 3.0 * rx.kick) * (1.0 - 0.6 * rx.calm);
        let body = Material([0.03, 0.03, 0.033], 0.5, 0.4);
        let riser = Material([0.02, 0.02, 0.022], 0.0, 0.7);
        let dark = [0.0; 3];
        let mut total = 0.0;
        for i in 0..32 {
            let x = i as f32 / 15.5 - 1.0;
            let a = x * 0.55;
            let yaw = a.to_degrees();
            let p = [a.sin() * 14.0, 1.28, a.cos() * 14.0 - 8.0];
            let mount = euler(0.0, yaw, 0.0);
            riser.draw(out, 3, Xf::tr([p[0], 0.6, p[2]], mount), dark);
            body.draw(out, 2, Xf::tr(p, mount), dark);
            // The motor turns about the pedestal, never the bar centre.
            let tilt = lean * (b * TAU / 8.0 + i as f32 * 0.35).sin();
            let rot = euler(0.0, yaw, tilt);
            let mid = add(add(p, [0.0, 0.06, 0.0]), m3_apply(&rot, [0.0, 1.14, 0.0]));
            let xf = Xf::tr(mid, rot);
            body.draw(out, 0, xf, dark);

            let edge = 1.0 - rx.calm * (0.2 + 0.65 * x.abs());
            let lvl = (rx.spec_at(x.abs() * 0.9 + 0.03) * 1.15).min(1.0);
            self.peaks[i] = lvl.max(self.peaks[i] - dt * 0.6);
            let pulse = self.rings.at(x.abs() * 16.0, 22.0, 0.2, 1.3);
            let seed = |j| h(i as i32 * 131 + j, 7);
            for j in 0..24 {
                let y = (j as f32 + 0.5) / 24.0;
                let want = match form {
                    0 if (y - self.peaks[i]).abs() < 0.5 / 24.0 => 1.0,
                    0 => {
                        if y < lvl {
                            0.55 + 0.45 * y
                        } else {
                            0.0
                        }
                    }
                    1 => {
                        let tail = (b * 4.0 - i as f32).rem_euclid(32.0);
                        (-tail * 0.45).exp() * (0.6 + 0.4 * (y * TAU * 0.5).sin())
                    }
                    2 => {
                        let centre = 0.5 + 0.36 * (x * 6.0 - c * 1.4).sin();
                        (1.0 - (y - centre).abs() / (0.09 + 0.07 * rx.bass_fast)).max(0.0)
                    }
                    3 => (0.06 + pulse).min(1.0),
                    _ => {
                        let cell = (y + c * 0.12 * (0.8 + 0.5 * seed(1))) * 6.0;
                        let density = 0.18 + 0.45 * rx.high_fast;
                        let on = super::lit::smooth01((density - seed(cell.floor() as i32 + 8)) * 10.0 + 0.5);
                        on * (-cell.fract() * 3.5).exp()
                    }
                };
                let k = i * 24 + j;
                self.levels[k] = self.from[k] + (want - self.from[k]) * mix;
                total += self.levels[k] * edge;
            }
            let row = &self.levels[i * 24..i * 24 + 24];
            for j in 0..24_usize {
                let y = (j as f32 + 0.5) / 24.0;
                let [r, g, b] = mul(lerp3(ca, cb, y), 2.5 * gain * edge);
                let pos = xf.point([0.0, (y - 0.5) * 2.2, -0.062]);
                out.draws.push(Draw {
                    mesh: 1,
                    xf: Xf::tr(pos, rot),
                    add: false,
                    p: [row[j.saturating_sub(1)], row[j], row[(j + 1).min(23)], -1.0],
                    e: [r, g, b, 0.0],
                });
            }
        }
        let bl = self.blinders * (0.02 + 0.3 * rx.tension * rx.tension + 0.4 * rx.impact).min(0.5);
        let warm = [1.0, 0.72, 0.42];
        Material([0.45; 3], 0.9, 0.32).draw(out, 6, Xf::t([0.0, 6.4, 5.4]), dark);
        for i in 0..8 {
            let xf = Xf::tr([-7.0 + i as f32 * 2.0, 6.05, 5.2], euler(18.0, 0.0, 0.0));
            Material([0.04, 0.04, 0.045], 0.6, 0.35).draw(out, 4, xf, dark);
            for x in [-0.15, 0.15] {
                let lamp = Xf::tr(xf.point([x, 0.0, -0.095]), euler(-72.0, 0.0, 0.0));
                Material([0.1; 3], 0.0, 0.25).draw(out, 5, lamp, mul(warm, 0.03 + 2.5 * bl));
            }
        }
        let wall = mul(lerp3(ca, cb, 0.5), (0.4 + 3.0 * total / 768.0) * gain);
        gear::lights(
            out,
            [
                ([0.0, 2.0, 4.5, 12.0], wall),
                ([-6.0, 5.9, 4.0, 10.0], mul(warm, 3.0 * bl)),
                ([6.0, 5.9, 4.0, 10.0], mul(warm, 3.0 * bl)),
                ([0.0, 4.0, -10.0, 14.0], [0.075, 0.0825, 0.1125]),
            ],
            [0.04, 0.044, 0.056],
            mul(ca, 0.3),
            mul(cb, 0.3),
            0.4,
        );
        gear::finish(out, rx, pal, 7, 0.1 * self.haze_amt * (1.0 + 0.5 * rx.tension));
    }
}
