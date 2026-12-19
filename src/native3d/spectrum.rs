//! spectrum_3d: the 32 bins folded round a circle of 64 light bars,
//! twice more on wider rings a little later. The mix ripples outwards
//! while the rings turn against each other (SpectrumShow.cs).

use std::f32::consts::TAU;

use super::mesh::{self, MeshData};
use super::rx::{ClkAcc, Rx};
use super::show::{CamRig, Frame, Pal, Show};
use super::stage::{self, BeamStyle, param};
use crate::showparams::ParamDef;

const RADII: [f32; 3] = [7.0, 11.0, 15.0];
const HIST: usize = 16;

pub struct Spectrum {
    rig: CamRig,
    spin_clk: ClkAcc,
    hist: [[f32; 32]; HIST],
    head: usize,
    elapsed: f32,
    height: f32,
    spin: f32,
    size: f32,
    spread: f32,
    zoom: f32,
}

impl Default for Spectrum {
    fn default() -> Self {
        Self {
            rig: CamRig::default(),
            spin_clk: ClkAcc::default(),
            hist: [[0.0; 32]; HIST],
            head: 0,
            elapsed: 0.0,
            height: 1.0,
            spin: 1.0,
            size: 1.0,
            spread: 0.8,
            zoom: 1.0,
        }
    }
}

impl Show for Spectrum {
    fn shader(&self) -> &'static str {
        "stage.wgsl"
    }

    fn build(&mut self) -> Vec<MeshData> {
        vec![mesh::plane(120.0, 36.0)]
    }

    fn params(&self) -> Vec<ParamDef> {
        vec![
            param("height", "Bar height", 0.3, 2.5, 1.0),
            param("spinamt", "Spin", 0.0, 4.0, 1.0),
            param("size", "Size", 0.5, 2.0, 1.0),
            param("spread", "Colour spread", 0.0, 1.0, 0.8),
            param("zoom", "Camera distance", 0.5, 2.0, 1.0),
        ]
    }

    fn set_params(&mut self, v: &[f32]) {
        if let [height, spin, size, spread, zoom] = *v {
            self.height = height;
            self.spin = spin;
            self.size = size;
            self.spread = spread;
            self.zoom = zoom;
        }
    }

    fn cut_in(&mut self) {
        self.rig.snap();
        self.hist.fill([0.0; 32]);
        self.elapsed = 0.0;
        self.head = 0;
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        // A tenth of a second per history slot, independent of frame rate.
        // Interpolate the delayed rings or the bars step at 10 Hz.
        self.elapsed += dt;
        while self.elapsed >= 0.1 {
            self.elapsed -= 0.1;
            self.head = (self.head + 1) % HIST;
            self.hist[self.head] = rx.spec;
        }
        let gain = rx.gain(0.55, 1.3);
        let tight = (1.0 - 0.35 * rx.tension) * (1.0 + 0.4 * rx.impact);
        let travel = self.spin_clk.step(rx.clk, self.spin);
        let phrase = rx.beat_s * (TAU / 64.0);
        let style = BeamStyle { core: 24.0, smoke: 0.4, ..BeamStyle::default() };
        for (r, radius) in RADII.into_iter().enumerate() {
            let slot = (self.head + HIST - r * 3) % HIST;
            let dir = if r % 2 == 0 { 1.0 } else { -1.0 };
            let spin = travel * 0.015 * dir + 0.4 * self.spin * (phrase + r as f32).sin();
            let rad = radius * tight * self.size;
            for i in 0usize..64 {
                let j = i.min(63 - i);
                let bin = if r == 0 {
                    rx.spec[j]
                } else {
                    let a = self.hist[slot][j];
                    a + (self.hist[(slot + 1) % HIST][j] - a) * (self.elapsed / 0.1)
                };
                let lvl = bin.clamp(0.0, 1.0).powf(0.8);
                let (s, c) = (i as f32 * (TAU / 64.0) + spin).sin_cos();
                let foot = [c * rad, 0.3, s * rad];
                let top = [foot[0], foot[1] + 0.4 + 14.0 * lvl * tight * self.height, foot[2]];
                let colour = pal.hue(0.02 + j as f32 / 31.0 * self.spread);
                let intensity = gain * (0.25 + 1.4 * lvl) * (1.0 - 0.18 * r as f32);
                out.beam(foot, top, 0.1, colour, intensity, style);
            }
        }
        out.mirror_floor(0.0, 140.0, 0.3);

        let swing = (rx.cam_beat * (TAU / 128.0)).sin();
        let r = 36.0 * (1.0 - 0.2 * rx.tension + 0.06 * phrase.sin());
        let y = 14.0 * (1.0 + 0.12 * (rx.cam_beat * (TAU / 48.0)).sin());
        let want = [swing.sin() * r, y, -swing.cos() * r];
        // Leave room for a full drop even before it starts. Following
        // the instantaneous radius here would cancel the drop's swell.
        let safe = RADII[2] * self.size * 1.4 + 5.5;
        out.cam = stage::orbit(&mut self.rig, rx, dt, want, 5.0, self.zoom, safe);
        stage::haze(out, rx, pal, 0, [
            ([0.0, 10.0, 14.0], 0.15, 0.07),
            ([0.0, 10.0, -14.0], 0.4, 0.049),
        ]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_halves_of_the_spectrum_echo_outwards() {
        let mut show = Spectrum::default();
        let mut f = Frame::default();
        let mut rx = Rx::default();
        rx.cam_beat = 0.0;
        let pal = Pal(Vec::new());
        for step in 0..7 {
            f.begin();
            rx.spec[0] = if step == 0 { 1.0 } else { 0.0 };
            show.frame(&rx, &pal, 0.1, &mut f);
            let m = f.floor.unwrap();
            assert_eq!((f.beams.len(), m.beams, m.draws), (192, 192, 0));
            for (i, beam) in f.beams.iter().enumerate() {
                let live = step == (i / 64) * 3 && matches!(i % 64, 0 | 63);
                assert_eq!(beam.end[1] > 1.0, live);
                assert_eq!(beam.start[1], 0.3);
            }
        }
    }
}
