//! Kit's ellipsoid of starlings, with a travelling fold across each kick.

use std::f32::consts::TAU;

use super::lit::{h, smooth01};
use super::mesh::{self, MeshData, V3, add, mul};
use super::rx::{ClkAcc, Rx};
use super::show::{CamRig, Frame, Pal, Show};
use super::stage::{self, param};
use super::xf::{euler, m3_apply};
use crate::showparams::ParamDef;

struct Bird {
    offset: V3,
    radius: f32,
    size: f32,
    shimmer: f32,
    light: f32,
}

// Smooth, deterministic gradient noise in flock space. Neighbours
// share the same bend even when the whole flock changes direction.
fn noise(x: f32, y: f32) -> f32 {
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let (u, v) = (x - x.floor(), y - y.floor());
    let grad = |a: i32, b: i32| {
        let key = (h(ix + a, iy + b) * 8.0) as i32;
        let (p, q) = (u - a as f32, v - b as f32);
        let (p, q) = if key & 4 == 0 { (p, q) } else { (q, p) };
        (if key & 1 == 0 { p } else { -p }) + 0.5 * (if key & 2 == 0 { q } else { -q })
    };
    let row = |b| grad(0, b) * (1.0 - smooth01(u)) + grad(1, b) * smooth01(u);
    row(0) * (1.0 - smooth01(v)) + row(1) * smooth01(v)
}
pub struct Murmuration {
    birds: Vec<Bird>,
    rig: CamRig,
    travel: ClkAcc,
    waves: [f32; 4],
    flock: f32,
    fold: f32,
    pull_amt: f32,
    wheel_amt: f32,
    hue_off: f32,
    zoom: f32,
}

impl Default for Murmuration {
    fn default() -> Self {
        Self {
            birds: Default::default(),
            rig: Default::default(),
            travel: Default::default(),
            waves: [2.0; 4],
            flock: 1.0,
            fold: 1.0,
            pull_amt: 1.0,
            wheel_amt: 1.0,
            hue_off: 0.1,
            zoom: 1.0,
        }
    }
}

impl Show for Murmuration {
    fn shader(&self) -> &'static str {
        "stage.wgsl"
    }

    fn params(&self) -> Vec<ParamDef> {
        vec![
            param("flock", "Flock size", 0.5, 2.0, 1.0),
            param("fold", "Fold", 0.0, 3.0, 1.0),
            param("pullamt", "Kick pull", 0.0, 2.0, 1.0),
            param("wheelamt", "Wheel", 0.0, 3.0, 1.0),
            param("hueoff", "Colour", 0.0, 1.0, 0.1),
            param("zoom", "Camera distance", 0.5, 2.0, 1.0),
        ]
    }

    fn set_params(&mut self, v: &[f32]) {
        if let [flock, fold, pull_amt, wheel_amt, hue_off, zoom] = *v {
            self.flock = flock;
            self.fold = fold;
            self.pull_amt = pull_amt;
            self.wheel_amt = wheel_amt;
            self.hue_off = hue_off;
            self.zoom = zoom;
        }
    }

    fn build(&mut self) -> Vec<MeshData> {
        self.birds = (0..1500)
            .map(|i| {
                let u = h(i, 1) * 2.0 - 1.0;
                let (s, c) = (h(i, 2) * TAU).sin_cos();
                let r = (1.0 - u * u).sqrt();
                let radius = h(i, 3).powf(0.6);
                Bird {
                    offset: mul([2.05 * r * c, 0.62 * u, r * s], radius),
                    radius,
                    size: 0.32 + 0.22 * h(i, 4),
                    shimmer: h(i, 5),
                    light: 0.5 + 0.5 * h(i, 6),
                }
            })
            .collect();
        Vec::new()
    }

    fn cut_in(&mut self) {
        self.rig.snap();
        self.waves.fill(2.0);
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        let t = self.travel.step(rx.clk, 1.0) * 0.04;
        let swing = (rx.beat_s * TAU / 128.0).sin();
        let centre = [t.sin() * 4.0, 4.0 + (t * 1.7).sin() * 1.5, (t * 2.0).sin() * 2.5];
        let vol = (10.0 + 2.0 * rx.bass_slow)
            * (1.0 + 0.16 * rx.calm)
            * (1.0 - 0.18 * rx.tension + 0.16 * rx.impact)
            * self.flock;
        let want = stage::kit_pose(rx, 32.0, 4.0 + 2.5 * swing, 1.0, 0.12);
        out.cam = stage::orbit(&mut self.rig, rx, dt, want, 5.0, self.zoom, 25.0);
        // Follow part of the figure eight. A fixed lens lets the kick
        // pull the wings in without the camera chasing their bounds.
        out.cam.look = mesh::lerp3(out.cam.look, centre, 0.7);
        out.cam.fov = 44.5;
        let eye = mesh::sub(out.cam.pos, centre);
        let depth = mesh::len(eye);
        let axis = mesh::norm(eye);
        // Wheel about broadside. A free-running yaw and a moving eye
        // used to line up end-on and hide one wing behind the other.
        let broadside = (-eye[0]).atan2(-eye[2]).to_degrees();
        let yaw = broadside + 24.0 * self.wheel_amt * swing + 20.0 * (t * 0.9).sin();
        let turn = euler(0.0, yaw, (t * 0.8).sin() * 12.0);
        if rx.kick_onset {
            self.waves.rotate_right(1);
            self.waves[0] = 0.0;
        }
        for age in &mut self.waves {
            *age = (*age + dt).min(2.0);
        }
        let gain = rx.gain(0.8, 2.0);
        for bird in &self.birds {
            let [x, y, z] = bird.offset;
            let nx = noise(x * 0.6 + t * 0.7, z * 0.6);
            let ny = noise(z * 0.6 + 13.0, y * 0.6 + t * 0.5);
            let d = add(bird.offset, mul([nx * 0.9, ny * 0.8, (nx - ny) * 0.6], self.fold));
            let mut wave = 0.0_f32;
            for &age in &self.waves {
                let delta = (d[0] * vol + 14.0 - age * 40.0) / 5.0;
                let env = smooth01(age / 0.08) * smooth01((2.0 - age) / 0.4);
                wave = wave.max((-delta * delta).exp() * env);
            }
            let r = vol * (1.0 - 0.28 * rx.kick * self.pull_amt - 0.18 * wave);
            let mut offset = m3_apply(&turn, mul(d, r));
            // Compress just the near wing at high Fold and Flock settings.
            let near = (mesh::dot(offset, axis) - (depth - 12.0)).max(0.0);
            offset = add(offset, mul(axis, near / (1.0 + near / 5.0) - near));
            let size = bird.size * (1.0 + 0.8 * rx.high_fast * bird.shimmer);
            let hue = self.hue_off + 0.35 * bird.radius + 0.1 * (t + d[0]).sin();
            let light = gain * 1.8 * (0.7 + 0.6 * wave) * bird.light;
            out.glow(add(centre, offset), size, pal.at(hue).map(|v| v * v * light));
        }
    }
}
