//! An 18 by 18 winch grid. Only the cable pays out. Its ceiling anchor never moves.

use std::f32::consts::TAU;

use super::gear::{self, Cycle, Material, Rings};
use super::mesh::{self, MeshData, mul};
use super::rx::{ClkAcc, Rx};
use super::show::{Frame, Geometry, Pal, Show};
use super::stage::{BeatClock, Shots, param};
use super::xf::{I3, Xf};
use crate::showparams::ParamDef;

pub struct Kinetic {
    shots: Shots,
    beats: BeatClock,
    travel: ClkAcc,
    cycle: Cycle,
    rings: Rings,
    history: [[f32; 9]; 54],
    head: usize,
    primed: bool,
    phase: f32,
    from: [f32; 324],
    pose: [f32; 324],
    depth: f32,
    glow: f32,
    haze_amt: f32,
    drift: f32,
    zoom: f32,
}

impl Default for Kinetic {
    fn default() -> Self {
        Self {
            shots: Default::default(),
            beats: Default::default(),
            travel: Default::default(),
            cycle: Default::default(),
            rings: Default::default(),
            history: [[0.0; 9]; 54],
            head: Default::default(),
            primed: Default::default(),
            phase: Default::default(),
            from: [0.0; 324],
            pose: [0.0; 324],
            depth: 1.0,
            glow: 1.0,
            haze_amt: 1.0,
            drift: 1.0,
            zoom: 1.0,
        }
    }
}

impl Show for Kinetic {
    fn shader(&self) -> &'static str {
        "gear.wgsl"
    }

    fn geometry(&self) -> Geometry {
        Geometry::Instanced
    }

    fn params(&self) -> Vec<ParamDef> {
        vec![
            param("depth", "Depth", 0.2, 2.0, 1.0),
            param("glow", "Glow", 0.2, 2.0, 1.0),
            param("hazeamt", "Haze", 0.0, 2.0, 1.0),
            param("drift", "Drift", 0.0, 2.0, 1.0),
            param("zoom", "Camera distance", 0.5, 2.0, 1.0),
        ]
    }

    fn set_params(&mut self, v: &[f32]) {
        if let [depth, glow, haze_amt, drift, zoom] = *v {
            self.depth = depth;
            self.glow = glow;
            self.haze_amt = haze_amt;
            self.drift = drift;
            self.zoom = zoom;
        }
    }

    fn build(&mut self) -> Vec<MeshData> {
        vec![
            mesh::sphere(0.13, 12, 8),
            mesh::rounded_box([1.0; 3], 0.0, 1),
            gear::lathe(&[[0.0, 0.06], [0.045, 0.06], [0.045, 0.0], [0.0, 0.0]], 8),
            mesh::rounded_box([14.2, 0.3, 14.2], 0.05, 2),
            mesh::plane(120.0, 36.0),
        ]
    }

    fn cut_in(&mut self) {
        self.shots = Shots::default();
        self.beats = BeatClock::default();
        self.cycle = Cycle::default();
        self.rings = Rings::default();
        self.primed = false;
        self.phase = 0.0;
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        let b = self.beats.step(rx.beat_s);
        let c = self.travel.step(rx.clk, 1.0);
        out.cam = self.shots.camera(b, dt, self.zoom, self.drift, |shot, sw| match shot {
            0 => ([3.0 * sw, 2.4, -15.0], [0.0, 4.6, 0.0], 0.82),
            1 => ([-14.0, 2.0, -12.0 + 2.0 * sw], [0.0, 5.2, 0.0], 0.9),
            2 => ([15.0, 8.5, -8.0 + 2.0 * sw], [0.0, 4.2, 0.0], 0.85),
            _ => ([2.0 * sw, 1.5, -13.0], [0.0, 5.8, 2.0], 0.95),
        });
        // Unity's three frames per row are 50 ms. Resample at 60 Hz
        // and seed the entire surface on a cut into the spectrogram.
        let row = std::array::from_fn(|i| rx.spec_at((i as f32 + 0.5) / 9.0));
        if !self.primed {
            self.history.fill(row);
            self.primed = true;
        }
        self.phase += dt * 60.0;
        while self.phase >= 1.0 {
            self.head = (self.head + 1) % 54;
            self.history[self.head] = row;
            self.phase -= 1.0;
        }
        self.rings.step(rx, dt, 0.35, 0.5);
        let (form, changed, mix) = self.cycle.step(b, &[0, 1, 2, 0, 3, 4, 0, 1, 3, 2]);
        if changed {
            self.from = self.pose;
        }
        let amp = self.depth * (0.55 + 0.6 * rx.bass_fast) * (1.0 - 0.55 * rx.calm);
        let gain = rx.gain(0.85, 1.2) * self.glow;
        let hue = b / 512.0;
        let (a, d) = (pal.hue(hue), pal.hue(hue + 0.4));
        gear::lights(
            out,
            [
                ([-9.0, 7.0, -6.0, 16.0], [0.36, 0.408, 0.51]),
                ([-5.0, 0.5, 5.0, 12.0], mul(a, 1.2 * gain)),
                ([5.0, 0.5, 5.0, 12.0], mul(d, 1.2 * gain)),
                ([0.0, 3.0, -10.0, 12.0], [0.09, 0.096, 0.12]),
            ],
            [0.06, 0.066, 0.084],
            mul(a, 0.25),
            mul(d, 0.25),
            0.5,
        );
        let ball = Material([0.85, 0.85, 0.86], 0.0, 0.55);
        let cable = Material([0.05, 0.05, 0.055], 0.8, 0.4);
        let cap = Material([0.1, 0.1, 0.11], 1.0, 0.3);
        let dark = [0.0; 3];
        Material([0.02, 0.02, 0.022], 0.3, 0.6).draw(out, 3, Xf::t([0.0, 9.15, 0.0]), dark);
        for i in 0..324 {
            let (ix, iz) = (i % 18, i / 18);
            let (x, z) = (ix as f32 / 8.5 - 1.0, iz as f32 / 8.5 - 1.0);
            let r = x.hypot(z);
            let want = match form {
                0 => {
                    let bin = if ix < 9 { 8 - ix } else { ix - 9 };
                    self.history[(self.head + 54 - iz * 3) % 54][bin] * 2.2 - 0.9
                }
                1 => (r * 7.0 - c * 1.6).cos() * (1.0 - 0.225 * r),
                2 => {
                    let (s, t) = (b * TAU / 32.0).sin_cos();
                    (x * t + z * s) * (0.7 + 0.4 * rx.mid_fast)
                }
                3 => (x * 3.2 + c * 0.9).sin() * (z * 3.2 - c * 0.7).cos() * (0.6 + 0.5 * rx.high_fast),
                _ => (0.9 - 1.6 * r * r) * (0.5 + 0.8 * rx.bass_fast),
            };
            self.pose[i] = self.from[i] + (want - self.from[i]) * mix;
            let (px, pz, dist) = (x * 5.95, z * 5.95, r * 5.95);
            let lift = self.pose[i] * amp + self.rings.at(dist, 4.5, 1.6, 0.9);
            let y = 4.6 + 2.1 * lift.clamp(-1.4, 1.4);
            let lvl = (0.5 + lift / 2.4).clamp(0.0, 1.0);
            let col = pal.hue(hue + 0.25 * lvl + 0.05 * dist);
            ball.draw(out, 0, Xf::t([px, y, pz]), mul(col, (0.35 + 1.1 * lvl) * gain));
            let len = 9.0 - y - 0.13;
            cable.draw(out, 1, Xf::trs([px, 9.0 - len * 0.5, pz], I3, [0.008, len, 0.008]), dark);
            cap.draw(out, 2, Xf::t([px, 8.94, pz]), dark);
        }
        gear::finish(out, rx, pal, 4, 0.08 * self.haze_amt);
    }
}
