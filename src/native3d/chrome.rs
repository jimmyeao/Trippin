//! Liquid metal in two reflected rooms. A damped spring carries the kick around the cluster.

use super::lit::h;
use super::mesh::MeshData;
use super::mesh::{V3, add, cross, dot, len, mul, norm, sub};
use super::rx::Rx;
use super::rx::{ClkAcc, follow};
use super::show::CamRig;
use super::show::{Frame, Pal, Screen, Show};
use super::stage;
use super::stage::param;
use crate::showparams::ParamDef;
use std::f32::consts::TAU;

pub struct Chrome {
    rig: CamRig,
    orbit: ClkAcc,
    offset: [V3; 10],
    velocity: [V3; 10],
    next: i32,
    gather: f32,
    burst: f32,
    blobs: f32,
    melt: f32,
    spread: f32,
    swirl: f32,
    shine: f32,
    film: f32,
    tint: f32,
    room: f32,
    zoom: f32,
}
impl Default for Chrome {
    fn default() -> Self {
        Self {
            rig: Default::default(),
            orbit: Default::default(),
            offset: [[0.0; 3]; 10],
            velocity: [[0.0; 3]; 10],
            next: 0,
            gather: 0.0,
            burst: 0.0,
            blobs: 8.0,
            melt: 1.1,
            spread: 1.0,
            swirl: 1.0,
            shine: 1.0,
            film: 0.5,
            tint: 0.6,
            room: 1.0,
            zoom: 1.0,
        }
    }
}
impl Show for Chrome {
    fn shader(&self) -> &'static str {
        "chrome.wgsl"
    }
    fn geometry(&self) -> super::show::Geometry {
        super::show::Geometry::Screen
    }
    fn screens(&self) -> &'static [Screen] {
        &[Screen::Sky]
    }
    fn images(&self) -> &'static [super::maps::Map] {
        &[super::maps::Map::Studio, super::maps::Map::Neon]
    }
    fn params(&self) -> Vec<ParamDef> {
        vec![
            param("blobs", "Blobs", 3.0, 10.0, 8.0),
            param("melt", "Melt", 0.3, 4.0, 1.1),
            param("spread", "Spread", 0.5, 2.0, 1.0),
            param("swirl", "Swirl", 0.0, 3.0, 1.0),
            param("shine", "Shine", 0.3, 2.5, 1.0),
            param("film", "Thin film", 0.0, 1.5, 0.5),
            param("tint", "Colour tint", 0.0, 1.0, 0.6),
            param("room", "Room", 0.0, 1.0, 1.0),
            param("zoom", "Camera distance", 0.5, 2.0, 1.0),
        ]
    }
    fn set_params(&mut self, v: &[f32]) {
        if let [blobs, melt, spread, swirl, shine, film, tint, room, zoom] = *v {
            self.blobs = blobs;
            self.melt = melt;
            self.spread = spread;
            self.swirl = swirl;
            self.shine = shine;
            self.film = film;
            self.tint = tint;
            self.room = room;
            self.zoom = zoom;
        }
    }
    fn build(&mut self) -> Vec<MeshData> {
        Vec::new()
    }

    fn cut_in(&mut self) {
        self.rig.snap();
        self.offset.fill([0.0; 3]);
        self.velocity.fill([0.0; 3]);
    }
    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        super::scenery::globals(rx, pal, out);
        let n = self.blobs.round().clamp(3.0, 10.0) as usize;
        let swing = (rx.beat_s * TAU / 128.0).sin();
        let t = self.orbit.step(rx.clk, self.swirl) * 0.08;
        self.gather = follow(self.gather, rx.calm, 0.5, 0.8, dt);
        self.burst = follow(self.burst, rx.impact, 8.0, 1.2, dt);
        let reach = (6.5 + 2.4 * rx.bass_slow) * self.spread * (1.0 - 0.6 * self.gather) * (1.0 + 0.8 * self.burst);
        if rx.kick_onset && rx.calm < 0.6 {
            let k = self.next as usize % n;
            self.next += 1;
            let dir = norm([h(self.next, 1) - 0.5, 0.6 * h(self.next, 2), h(self.next, 3) - 0.5]);
            self.velocity[k] = add(self.velocity[k], mul(dir, (9.0 + 8.0 * rx.bass_fast) * self.spread));
        }
        let dt = dt.min(0.05);
        let melt = self.melt * (1.0 + 0.6 * self.gather);
        // Frame the largest possible resting ball once. A zoom driven by
        // the live bounds would undo the expansion on every kick.
        let sy = 0.94 * 23.0_f32.to_radians().tan();
        let sx = sy * out.aspect;
        let narrow = sx.min(sy).atan().sin();
        let min_radius = (18.5 + 1.6 * self.melt).max((6.0 + 1.2 * self.melt) / narrow);
        let want = stage::kit_pose(rx, 19.5, 8.0, 0.8, 0.06);
        out.cam = stage::orbit(&mut self.rig, rx, dt, want, 7.0, self.zoom, min_radius);
        out.cam.fov = 46.0;
        out.cam.look = [0.0, 7.0, 0.0];
        let view = sub(out.cam.look, out.cam.pos);
        let distance = len(view);
        let forward = norm(view);
        let right = norm(cross([0.0, 1.0, 0.0], forward));
        let up = cross(forward, right);
        out.g[0] = [n as f32, melt, 1.4 * self.shine, t * 0.05];
        out.g[1] = [self.film, self.tint, self.room, rx.gain(0.85, 1.15)];
        for i in 0..n {
            self.velocity[i] = add(mul(self.velocity[i], 1.0 - 7.0 * dt), mul(self.offset[i], -38.0 * dt));
            self.offset[i] = add(self.offset[i], mul(self.velocity[i], dt));
            let ph = i as f32 * 2.399963;
            let angle = t * (0.7 + 0.25 * (i % 3) as f32) * if i % 2 == 0 { 1.0 } else { -1.0 } + ph + 0.6 * swing;
            let (s, c) = (0.55 * (t * 0.9 + ph * 1.7).sin()).sin_cos();
            let dir = [angle.cos() * c, 0.8 * s, angle.sin() * c];
            let v = add(mul(dir, reach * (0.45 + 0.55 * h(i as i32, 7))), self.offset[i]);
            // Limit the orbit itself at extreme Spread so the lens never
            // zooms away in response to a kick or a large band.
            let excess = (len(v) - 7.0).max(0.0);
            let p = mul(v, (7.0 + excess / (1.0 + excess / 3.0)) / (7.0 + excess));
            let band = rx.spec_at((i as f32 + 0.5) / n as f32 * 0.85);
            let r = (1.1 + 0.9 * h(i as i32, 8)) * (1.0 + 0.45 * band + 0.2 * rx.bass_fast) * (1.0 + 0.5 * self.gather);
            // Reserve the radius normal to each frustum plane, including
            // the smooth union (less than 0.73 k for ten equal distances).
            // Ease only the outer part of an orbit back towards the centre.
            let guard = r + 0.75 * melt;
            let projected = |axis, slope: f32| {
                let room = distance * slope - guard * slope.hypot(1.0);
                (dot(p, axis).abs() - dot(p, forward) * slope) / room.max(0.01)
            };
            let extent = projected(right, sx).max(projected(up, sy));
            let edge = (extent - 0.8).max(0.0);
            let scale = (0.8 + edge / (1.0 + 5.0 * edge)) / (0.8 + edge);
            let centre = add(out.cam.look, mul(p, scale));
            out.g[20 + i] = [centre[0], centre[1], centre[2], r];
            let [red, g, b] = pal.hue(i as f32 / n as f32 * 0.8 + 0.05 * (t * 0.3).sin());
            out.g[30 + i] = [red, g, b, 0.0];
        }
    }
}
