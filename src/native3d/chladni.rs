//! chladni_3d: a Chladni plate, flexing around its rest position
//! every beat. The sand traces nodes of the mode even while a kick
//! travels across the surface (ChladniShow.cs, WireSurface mode 2).

use std::f32::consts::TAU;

use super::lit::smooth01;
use super::mesh::{self, MeshData};
use super::rx::{ClkAcc, KickStroke, Rx};
use super::show::{CamRig, Draw, Frame, Pal, Show};
use super::stage::{self, BeatClock, param};
use super::xf::{Xf, euler};
use crate::showparams::ParamDef;

const MODES: [[f32; 2]; 6] = [[1.0, 2.0], [2.0, 3.0], [3.0, 4.0], [2.0, 5.0], [4.0, 5.0], [3.0, 6.0]];

pub struct Chladni {
    rig: CamRig,
    spin: ClkAcc,
    beats: BeatClock,
    stroke: KickStroke,
    // Four (age, kick peak) pairs so a new kick doesn't flatten the
    // previous crest while it's still travelling towards the corners.
    strikes: [(f32, f32); 4],
    depth: f32,
    ripple: f32,
    spin_amt: f32,
    hue: f32,
    zoom: f32,
}

impl Default for Chladni {
    fn default() -> Self {
        Self {
            rig: CamRig::default(),
            spin: ClkAcc::default(),
            beats: BeatClock::default(),
            stroke: KickStroke::default(),
            strikes: [(2.0, 0.0); 4],
            depth: 1.0,
            ripple: 1.0,
            spin_amt: 1.0,
            hue: 0.45,
            zoom: 1.0,
        }
    }
}

impl Show for Chladni {
    fn shader(&self) -> &'static str {
        "stage.wgsl"
    }

    fn build(&mut self) -> Vec<MeshData> {
        vec![mesh::grid(180, 180), mesh::plane(120.0, 40.0)]
    }

    fn params(&self) -> Vec<ParamDef> {
        vec![
            param("depth", "Plate depth", 0.2, 2.5, 1.0),
            param("ripple", "Kick ripple", 0.0, 3.0, 1.0),
            param("spinamt", "Spin", 0.0, 3.0, 1.0),
            param("hue", "Colour", 0.0, 1.0, 0.45),
            param("zoom", "Camera distance", 0.5, 2.0, 1.0),
        ]
    }

    fn set_params(&mut self, v: &[f32]) {
        if let [depth, ripple, spin_amt, hue, zoom] = *v {
            self.depth = depth;
            self.ripple = ripple;
            self.spin_amt = spin_amt;
            self.hue = hue;
            self.zoom = zoom;
        }
    }

    fn cut_in(&mut self) {
        self.rig.snap();
        self.beats = BeatClock::default();
        self.stroke = KickStroke::default();
        self.strikes = [(2.0, 0.0); 4];
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        let b = self.beats.step(rx.beat_s);
        let phrase = b * (TAU / 64.0);
        let block = (b / 16.0).floor() as i32;
        let prev = MODES[(block - 1).rem_euclid(6) as usize];
        let next = MODES[block.rem_euclid(6) as usize];
        let m = smooth01(b.rem_euclid(16.0));
        let n = prev[0] + (next[0] - prev[0]) * m + 0.53 * rx.mid_fast;
        let k = prev[1] + (next[1] - prev[1]) * m + 0.42 * rx.high_fast;
        let quiet = 1.0 - 0.6 * rx.tension;
        // Full inversion twice per beat buried the actual strike. Keep
        // the modes legible between hits, with a small standing vibration.
        let amp = (2.2 + 2.45 * rx.bass_fast + 1.8 * rx.impact) * quiet * self.depth;
        let vib = 0.78 + 0.22 * (b * TAU).cos();
        let strike = self.stroke.step(rx, dt) * quiet * self.ripple;
        out.g[0] = [n, k, amp, vib];
        if rx.kick_onset {
            self.strikes.rotate_right(1);
            self.strikes[0] = (0.0, 0.0);
        }
        for (i, (age, peak)) in self.strikes.iter_mut().enumerate() {
            // The onset precedes Pulse's peak. Catch the eased attack
            // on the newest strike only, then let it coast to the rim.
            if i == 0 && *age < 0.1 {
                *peak = (*peak).max(rx.kick);
            }
            *age = (*age + dt).min(2.0);
            let envelope = smooth01(*age / 0.044) * (-2.5 * *age).exp();
            out.g[1][i] = 32.0 * *age;
            out.g[2][i] = 10.0 * *peak * envelope * quiet * self.ripple;
        }
        let hue = self.hue + 0.1 * (phrase * 0.5).sin();
        let yaw = self.spin.step(rx.clk, self.spin_amt) * 0.4 + 25.0 * self.spin_amt * phrase.sin();
        out.draws.push(Draw {
            xf: Xf::tr([0.0, 3.0, 0.0], euler(0.0, yaw, 0.0)),
            add: true,
            ..Draw::at(0, [0.0; 3], [2.0, hue, 0.8 * rx.gain(0.35, 1.6), strike])
        });
        // A low, shallow arc puts the lit plate across about four fifths
        // of a 16:9 frame. Keep the eye outside even a raised corner.
        let swing = (rx.cam_beat * (TAU / 128.0)).sin();
        let r = 42.5 + 0.7 * phrase.sin() - 0.45 * rx.tension;
        let y = 16.5 + 1.2 * (rx.cam_beat * (TAU / 48.0)).sin();
        let want = [swing.sin() * r, y, -swing.cos() * r];
        out.cam = stage::orbit(&mut self.rig, rx, dt, want, 1.25, self.zoom, 37.0);
        stage::haze(out, rx, pal, 1, [([0.0, 8.0, 30.0], 0.45, 0.05)]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_peak_after_onset_travels_without_restarting_the_mode() {
        let mut show = Chladni::default();
        let mut rx = Rx::default();
        rx.cam_beat = 0.0;
        rx.beat_s = 16.5;
        let pal = Pal(vec![[1.0; 3]; 8]);
        let mut f = Frame::default();
        rx.kick_onset = true;
        show.frame(&rx, &pal, 0.02, &mut f);
        let mode = f.g[0];
        assert_eq!(f.g[2][0], 0.0);
        assert!(f.draws[0].p[3] > 0.8); // centre moves before the ripple peaks
        f.begin();
        rx.kick_onset = false;
        rx.kick = 0.7;
        show.frame(&rx, &pal, 0.06, &mut f);
        let peak = f.g[2][0];
        assert!(peak > 5.0);
        f.begin();
        rx.kick = 0.0;
        show.frame(&rx, &pal, 0.2, &mut f);
        assert!(f.g[1][0] > 8.0 && f.g[2][0] > 0.0 && f.g[2][0] < peak);
        assert_eq!(f.g[0], mode);
        show.cut_in();
        f.begin();
        show.frame(&rx, &pal, 0.02, &mut f);
        assert_eq!(f.g[2], [0.0; 4]);
    }
}
