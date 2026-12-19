//! tesseract_3d: two nested hypercubes. Six independent turns fold the
//! edges through one another, bass moves the 4D eye and the kick expands
//! the whole cage (TesseractShow.cs).

use std::f32::consts::TAU;

use super::mesh::{self, MeshData, V3};
use super::rx::{ClkAcc, Rx};
use super::show::{CamRig, Frame, Pal, Show};
use super::stage::{self, BeamStyle, BeatClock, param};
use crate::showparams::ParamDef;

const PLANES: [(usize, usize, f32); 6] = [
    (0, 1, 0.031), (0, 2, 0.023), (1, 2, 0.017),
    (0, 3, 0.041), (1, 3, 0.029), (2, 3, 0.019),
];
const CENTRE: V3 = [0.0, 16.5, 0.0];

/// Each bit chooses a sign. Leave w unprojected for the depth colours.
fn project(v: usize, turns: &[(f32, f32); 6], d: f32) -> (V3, f32) {
    let mut p: [f32; 4] = std::array::from_fn(|b| if v & (1 << b) == 0 { -1.0 } else { 1.0 });
    for (k, &(i, j, _)) in PLANES.iter().enumerate() {
        let (s, c) = turns[k];
        (p[i], p[j]) = (p[i] * c - p[j] * s, p[i] * s + p[j] * c);
    }
    let w = p[3];
    (mesh::mul([p[0], p[1], p[2]], 1.0 / (d - w).max(1.2)), w)
}

pub struct Tesseract {
    rig: CamRig,
    spin: ClkAcc,
    beats: BeatClock,
    size_amt: f32,
    spin_amt: f32,
    pulse: f32,
    hue: f32,
    zoom: f32,
}

impl Default for Tesseract {
    fn default() -> Self {
        Self {
            rig: CamRig::default(),
            spin: ClkAcc::default(),
            beats: BeatClock::default(),
            size_amt: 1.0,
            spin_amt: 1.0,
            pulse: 1.0,
            hue: 0.55,
            zoom: 1.0,
        }
    }
}

impl Show for Tesseract {
    fn shader(&self) -> &'static str {
        "stage.wgsl"
    }

    fn build(&mut self) -> Vec<MeshData> {
        vec![mesh::plane(120.0, 36.0)]
    }

    fn params(&self) -> Vec<ParamDef> {
        vec![
            param("sizeamt", "Size", 0.5, 2.0, 1.0),
            param("spinamt", "Spin", 0.0, 3.0, 1.0),
            param("pulse", "Pulse", 0.0, 3.0, 1.0),
            param("hue", "Colour", 0.0, 1.0, 0.55),
            param("zoom", "Camera distance", 0.5, 2.0, 1.0),
        ]
    }

    fn set_params(&mut self, v: &[f32]) {
        if let [size_amt, spin_amt, pulse, hue, zoom] = *v {
            self.size_amt = size_amt;
            self.spin_amt = spin_amt;
            self.pulse = pulse;
            self.hue = hue;
            self.zoom = zoom;
        }
    }

    fn cut_in(&mut self) {
        self.rig.snap();
        self.beats = BeatClock::default();
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        let want = stage::kit_pose(rx, 38.0, 12.0, 1.0, 0.2);
        out.cam = stage::orbit(&mut self.rig, rx, dt, want, CENTRE[1], self.zoom, 30.0);
        out.cam.look = CENTRE;
        let clk = self.spin.step(rx.clk, self.spin_amt);
        let phrase = self.beats.step(rx.beat_s) * (TAU / 64.0);
        let turns = std::array::from_fn(|k| {
            let swing = (phrase * (1.0 + k as f32 * 0.13) + k as f32).sin();
            (PLANES[k].2 * clk + 0.6 * self.spin_amt * swing).sin_cos()
        });
        let d = 3.4 - 0.7 * (rx.bass_fast * self.pulse).min(1.3);
        let points: [(V3, f32); 16] = std::array::from_fn(|v| project(v, &turns, d));
        let swell = 1.0 + 0.22 * rx.bass_fast * self.pulse;
        let size = 7.0 * self.size_amt * swell * (1.0 - 0.4 * rx.tension) * (1.0 + 0.5 * rx.impact);
        // All 4D corners have length 2. The largest possible projected
        // radius is max sqrt(4-w²)/(d-w). Reserve room for the kick
        // *before* limiting the scale so the cage still pumps on loud bass.
        let pulse = 0.12 * self.pulse;
        let limit = 16.0 / (1.0 + pulse);
        let scale = size * (d - 0.6);
        let bound = 2.0 * scale / (d * d - 4.0).sqrt();
        let excess = (bound - 0.8 * limit).max(0.0);
        let radius = bound.min(0.8 * limit) + excess / (1.0 + excess / (0.2 * limit));
        let scale = scale * (radius / bound.max(1e-6));

        // Tighten the lens by 1.3x unless a corner would clip. Fit the
        // outer cage at full pulse so a kick never drives the lens.
        let centre = mesh::sub(CENTRE, out.cam.pos);
        let forward = mesh::norm(centre);
        let right = mesh::norm(mesh::cross([0.0, 1.0, 0.0], forward));
        let up = mesh::cross(forward, right);
        let mut slope = 26.0_f32.to_radians().tan() / 1.3;
        for &(p, _) in &points {
            let v = mesh::add(centre, mesh::mul(p, scale * (1.0 + pulse)));
            let x = (mesh::dot(v, right).abs() + 0.2) / out.aspect.max(0.01);
            let y = mesh::dot(v, up).abs() + 0.2;
            slope = slope.max(x.max(y) / (mesh::dot(v, forward) - 0.2));
        }
        out.cam.fov = 2.0 * slope.atan().to_degrees();
        let scale = scale * (1.0 + pulse * rx.kick);
        let gain = rx.gain(0.6, 1.5);
        for (factor, hue, level) in [(1.0, 0.0, 1.0), (0.55, 0.15, 0.8)] {
            let at = |v: usize| mesh::add(CENTRE, mesh::mul(points[v].0, scale * factor));
            for v in 0..16 {
                for bit in 0..4 {
                    let u = v ^ (1 << bit);
                    if u < v {
                        continue;
                    }
                    let w = 0.5 * (points[v].1 + points[u].1);
                    let c = pal.hue(self.hue + 0.3 * w + hue);
                    let light = gain * (0.8 + 0.45 * w).max(0.0) * level;
                    stage::beam(out, at(v), at(u), 0.05, c, light, BeamStyle::default());
                }
            }
        }
        out.mirror_floor(0.0, 140.0, 0.3);
        stage::env(out, rx, pal, 0, 0.07);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kick_expands_the_cage_without_zooming_the_lens() {
        let mut show = Tesseract::default();
        let mut rx = Rx::default();
        rx.cam_beat = 0.0;
        rx.bass_fast = 1.0;
        let mut f = Frame::default();
        let pal = Pal(vec![[1.0; 3]; 8]);
        show.frame(&rx, &pal, 0.0, &mut f);
        let fov = f.cam.fov;
        let radius = |[x, y, z, _]: [f32; 4]| mesh::len(mesh::sub([x, y, z], CENTRE));
        let before = radius(f.beams[0].start);
        f.begin();
        rx.kick = 1.0;
        show.frame(&rx, &pal, 0.0, &mut f);
        assert_eq!(f.cam.fov, fov);
        assert!((radius(f.beams[0].start) / before - 1.12).abs() < 1e-5);
    }
}
