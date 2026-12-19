//! Eight ink drops. Sort the compact volumes along the view ray before compositing.

use super::lit::h;
use super::mesh::MeshData;
use super::mesh::{V3, dot, norm, sub};
use super::rx::Rx;
use super::scenery::{camera, vivid};
use super::show::{Frame, Pal, Screen, Show};
use super::stage::param;
use crate::showparams::ParamDef;
use std::f32::consts::TAU;

#[derive(Default, Clone, Copy)]
struct Drop {
    x: f32,
    z: f32,
    age: f32,
    size: f32,
    colour: V3,
}
impl Ink {
    fn drip(&mut self, pal: &Pal, size: f32) {
        self.sequence += 1;
        let i = self.sequence;
        let slot = self.drops.iter_mut().max_by(|a, b| a.age.total_cmp(&b.age)).unwrap();
        *slot = Drop {
            x: ((i as f32 * 0.618034).fract() - 0.5) * 13.0,
            z: (h(i, 2) - 0.5) * 5.0,
            age: 0.001,
            size: size * self.dropsize,
            colour: vivid(pal.hue(self.hue + i as f32 * 0.21), 0.85),
        };
    }
}
pub struct Ink {
    drops: [Drop; 8],
    time: f32,
    sequence: i32,
    bar: Option<i32>,
    calm_bar: Option<i32>,
    dropsize: f32,
    density: f32,
    billow: f32,
    glow: f32,
    inkspeed: f32,
    hue: f32,
    zoom: f32,
}
impl Default for Ink {
    fn default() -> Self {
        Self {
            drops: [Drop { age: 99.0, ..Default::default() }; 8],
            time: 0.0,
            sequence: 0,
            bar: None,
            calm_bar: None,
            dropsize: 1.0,
            density: 1.0,
            billow: 1.0,
            glow: 1.0,
            inkspeed: 1.0,
            hue: 0.0,
            zoom: 1.0,
        }
    }
}
impl Show for Ink {
    fn shader(&self) -> &'static str {
        "ink.wgsl"
    }
    fn geometry(&self) -> super::show::Geometry {
        super::show::Geometry::Screen
    }
    fn screens(&self) -> &'static [Screen] {
        &[Screen::Sky, Screen::Alpha]
    }

    fn params(&self) -> Vec<ParamDef> {
        vec![
            param("dropsize", "Drop size", 0.5, 1.8, 1.0),
            param("density", "Density", 0.3, 2.5, 1.0),
            param("billow", "Billow", 0.0, 2.5, 1.0),
            param("glow", "Glow", 0.3, 2.5, 1.0),
            param("inkspeed", "Ink speed", 0.3, 2.5, 1.0),
            param("hue", "Colour", 0.0, 1.0, 0.0),
            param("zoom", "Camera distance", 0.5, 2.0, 1.0),
        ]
    }
    fn set_params(&mut self, v: &[f32]) {
        if let [dropsize, density, billow, glow, inkspeed, hue, zoom] = *v {
            self.dropsize = dropsize;
            self.density = density;
            self.billow = billow;
            self.glow = glow;
            self.inkspeed = inkspeed;
            self.hue = hue;
            self.zoom = zoom;
        }
    }
    fn build(&mut self) -> Vec<MeshData> {
        Vec::new()
    }

    fn cut_in(&mut self) {
        self.bar = None;
        self.calm_bar = None;
    }
    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        super::scenery::globals(rx, pal, out);
        let delta = dt * self.inkspeed * ((0.7 + 0.6 * rx.lum) * (1.0 - rx.calm) + 0.45 * rx.calm);
        self.time += delta;
        for d in &mut self.drops {
            d.age += delta;
        }
        let bar = (rx.beat_s / 4.0).floor() as i32;
        let calm = bar.div_euclid(2);
        // Seed an established plume on first use so even a quiet cut-in
        // has a subject while the first real drip grows.
        if self.calm_bar.is_none() && self.drops.iter().all(|d| d.age > 11.0) {
            for age in [5.0, 2.8, 1.1] {
                self.drip(pal, 1.0);
                let newest = self.drops.iter_mut().min_by(|a, b| a.age.total_cmp(&b.age)).unwrap();
                newest.age = age;
            }
        }
        if rx.kick_onset && rx.calm < 0.5 && self.bar != Some(bar) {
            self.bar = Some(bar);
            self.drip(pal, 0.8 + 0.5 * rx.bass_fast);
        }
        if self.calm_bar.replace(calm).is_some_and(|b| b != calm) && rx.calm >= 0.5 {
            self.drip(pal, 1.2);
        }
        if rx.dropped {
            for size in [1.3, 1.1, 1.2] {
                self.drip(pal, size);
            }
        }
        let a = 0.35 * (rx.beat_s * TAU / 128.0).sin();
        out.cam = camera([12.0 * a.sin(), 3.6, -12.0 * a.cos()], [0.0, 4.6, 0.0], self.zoom.max(1.0), 52.0);
        let axis = norm(sub(out.cam.look, out.cam.pos));
        let mut live = self.drops;
        let depth = |d: &Drop| dot(axis, [d.x, 0.0, d.z]);
        live.sort_by(|a, b| depth(a).total_cmp(&depth(b)));
        let mut n = 0;
        for d in live.iter().filter(|d| d.age <= 11.0) {
            let age = d.age;
            let s = d.size;
            let y = 8.7 - 5.8 * (1.0 - (-age * 0.42).exp()) * s;
            out.g[20 + n] = [d.x, y, d.z, age];
            out.g[28 + n] = [
                (0.35 + 0.9 * (1.0 - (-age * 0.3).exp())) * s * (1.0 + 0.09 * rx.kick),
                (0.16 + 0.06 * age) * s,
                (age - 0.8).max(0.0) * 0.5 * s,
                s,
            ];
            let (sn, cs) = ((d.x * 7.31 + d.z * 3.17) * TAU).sin_cos();
            out.g[44 + n] = [cs, -sn, 0.0, 0.0];
            let [r, g, b] = d.colour;
            let fade = super::lit::smooth01(age / 0.2) * ((11.0 - age) / 5.0).min(1.0);
            out.g[36 + n] = [r, g, b, fade / (1.0 + 0.06 * age)];
            n += 1;
        }
        out.g[0] = [n as f32, self.time, self.density, self.billow * (0.85 + 0.5 * rx.bass_fast)];
        out.g[1] = [self.glow * 1.9, rx.gain(0.85, 1.2), rx.kick, 0.0];
    }
}
