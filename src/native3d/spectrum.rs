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
    formation: f32,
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
            formation: 0.0,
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
            param("formation", "Formation", 0.0, 1.0, 0.0),
        ]
    }

    fn set_params(&mut self, v: &[f32]) {
        if let [height, spin, size, spread, zoom, ref rest @ ..] = *v {
            self.height = height;
            self.spin = spin;
            self.size = size;
            self.spread = spread;
            self.zoom = zoom;
            self.formation = rest.first().copied().unwrap_or_default().clamp(0.0, 1.0);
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
        let [_, twist, iris, fan] = stage::formation(rx.beat_s);
        let reach = self.formation * (0.72 + 0.28 * rx.mid_slow.clamp(0.0, 1.0));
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
                // Tilt the tips, never re-space the bins. Rotate around the
                // same centre so even a tall tilted bar stays inside the rig.
                let mut top = [foot[0], foot[1] + 0.4 + 14.0 * lvl * tight * self.height, foot[2]];
                if reach > 0.0 {
                    let wave = (i as f32 * (TAU / 16.0) + travel * 0.16 + r as f32).sin();
                    let amount = reach * lvl.sqrt();
                    let turn = amount * (dir * 0.88 * twist + 0.56 * fan * wave);
                    let radius = rad * (1.0 - amount * (0.74 * iris + 0.25 * fan * (1.0 - wave)));
                    let (st, ct) = turn.sin_cos();
                    top[0] = radius * (c * ct - s * st);
                    top[2] = radius * (s * ct + c * st);
                }
                let colour = pal.hue(0.02 + j as f32 / 31.0 * self.spread);
                let intensity = gain * (0.25 + 1.4 * lvl) * (1.0 - 0.18 * r as f32);
                out.beam(foot, top, 0.1, colour, intensity, style);
            }
        }
        out.mirror_floor(0.0, 140.0, 0.3);

        let swing = (rx.cam_beat * (TAU / 128.0)).sin();
        let r = 36.0 * (1.0 - 0.2 * rx.tension + 0.06 * phrase.sin());
        let y = 14.0 * (1.0 + 0.12 * (rx.cam_beat * (TAU / 48.0)).sin());
        // Rise over the converging tips and settle near the floor for the twist.
        let y = y + self.formation * (22.0 * iris + 5.0 * fan - 5.0 * twist);
        let want = [swing.sin() * r, y, -swing.cos() * r];
        // Leave room for a full drop even before it starts. Following
        // the instantaneous radius here would cancel the drop's swell.
        let safe = RADII[2] * self.size * 1.4 + 5.5;
        // In portrait, open up to reveal the whole iris. Frame the crown
        // by its configured height, never by the loudest bin this frame.
        let portrait = super::lit::smooth01((1.0 - out.aspect) / 0.4375);
        let zoom = self.zoom + portrait * self.formation * (0.25 + 0.19 * iris);
        let look_y = 5.0 + self.formation * 5.0 * (self.height - 1.0).max(0.0);
        out.cam = stage::orbit(&mut self.rig, rx, dt, want, look_y, zoom, safe);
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
    fn formations_move_the_tips_but_keep_each_bin_and_its_height() {
        let mut show = Spectrum::default();
        let mut rx = Rx::default();
        rx.spec.fill(0.8);
        let pal = Pal(Vec::new());
        let mut f = Frame::default();
        for beat in [16.0, 32.0, 48.0] {
            rx.beat_s = beat;
            show.set_params(&[1.0, 1.0, 1.0, 0.8, 1.0]);
            f.begin();
            show.frame(&rx, &pal, 0.7, &mut f);
            let original: Vec<_> = f.beams.iter().map(|b| (b.start, b.end)).collect();
            show.formation = 1.0;
            f.begin();
            show.frame(&rx, &pal, 0.0, &mut f);
            assert_eq!(f.beams.len(), 192);
            for (beam, (foot, tip)) in f.beams.iter().zip(original) {
                assert_eq!(foot, beam.start);
                assert_eq!(foot[0], tip[0]);
                assert_eq!(beam.end[1], tip[1]);
                assert!(beam.end[0].hypot(beam.end[2]) <= foot[0].hypot(foot[2]) + 1e-4);
            }
            assert_ne!(f.beams[1].end[0], f.beams[1].start[0]);
        }
    }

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
