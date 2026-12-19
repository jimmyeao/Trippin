//! A bell stroke accelerates the animal, then runs down its six filaments and three frilled arms.

use super::lit::{h, smooth01};
use super::mesh::MeshData;
use super::mesh::{self, V3, add, mul};
use super::ribbon::{Point, Ribbons};
use super::rx::ClkAcc;
use super::rx::{Rx, follow};
use super::show::Draw;
use super::show::{Frame, Pal, Screen, Show};
use super::stage::param;
use super::xf::{Xf, m3_apply};
use crate::showparams::ParamDef;
use std::f32::consts::TAU;

struct Jelly {
    p: V3,
    v: V3,
    age: f32,
    wave: f32,
    lift: f32,
    trail: [f32; 4],
    size: f32,
    hue: f32,
    seed: f32,
}
fn spawn(i: i32, initial: bool) -> Jelly {
    let z = 3.0 + 23.0 * h(i, 1);
    let half = (z + 12.0) * 0.48;
    let y = if initial { 9.0 + (h(i, 3) - 0.5) * 1.65 * half } else { 9.0 - half - 3.0 };
    Jelly {
        p: [(h(i, 2) - 0.5) * 2.65 * half, y, z],
        v: [0.0, 0.3, 0.0],
        size: 1.1 + 1.2 * h(i, 4),
        hue: h(i, 5),
        seed: h(i, 6),
        age: 1.0 + 3.0 * h(i, 7),
        wave: 3.0,
        lift: 0.0,
        trail: [0.0; 4],
    }
}
pub struct Jellyfish {
    tubes: Ribbons,
    clock: ClkAcc,
    animals: [Jelly; 8],
    seed: i32,
    count: f32,
    size: f32,
    pulse: f32,
    tentacle: f32,
    glow: f32,
    snow: f32,
    zoom: f32,
}
impl Default for Jellyfish {
    fn default() -> Self {
        Self {
            tubes: Default::default(),
            clock: Default::default(),
            animals: std::array::from_fn(|i| spawn(i as i32 + 1, true)),
            seed: 8,
            count: 7.0,
            size: 1.0,
            pulse: 1.0,
            tentacle: 1.0,
            glow: 1.0,
            snow: 0.0,
            zoom: 1.0,
        }
    }
}
impl Show for Jellyfish {
    fn shader(&self) -> &'static str {
        "jellyfish.wgsl"
    }

    fn screens(&self) -> &'static [Screen] {
        &[Screen::Sky]
    }

    fn params(&self) -> Vec<ParamDef> {
        vec![
            param("count", "Jellies", 2.0, 8.0, 7.0),
            param("size", "Size", 0.5, 1.8, 1.0),
            param("pulse", "Pulse", 0.2, 2.0, 1.0),
            param("tentacle", "Tentacles", 0.3, 2.0, 1.0),
            param("glow", "Glow", 0.3, 2.5, 1.0),
            param("snow", "Snow", 0.0, 1.0, 0.0),
            param("zoom", "Camera distance", 0.5, 2.0, 1.0),
        ]
    }
    fn set_params(&mut self, v: &[f32]) {
        if let [count, size, pulse, tentacle, glow, snow, zoom] = *v {
            self.count = count;
            self.size = size;
            self.pulse = pulse;
            self.tentacle = tentacle;
            self.glow = glow;
            self.snow = snow;
            self.zoom = zoom;
        }
    }
    fn build(&mut self) -> Vec<MeshData> {
        vec![self.tubes.mesh(72, 24, 6), mesh::grid(48, 24)]
    }
    fn dynamic_mesh(&self) -> Option<(usize, &[mesh::Vertex])> {
        Some((0, &self.tubes.vertices))
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        super::scenery::globals(rx, pal, out);
        let dt = dt.min(0.05);
        let t = self.clock.step(rx.clk, 1.0) * 0.5;
        let ph = rx.beat_s * TAU / 128.0;
        let swing = ph.sin();
        let gain = rx.gain(0.85, 1.2);
        let eye = [(ph * 0.5).sin() * 1.5, 9.0, -12.0];
        out.cam = super::scenery::camera(eye, add(eye, [0.0, 1.5, 20.0]), self.zoom.max(0.94), 52.0);
        let n = self.count.round().clamp(2.0, 8.0) as usize;
        // Keep the individual swimming cycles running under a shared
        // squeeze. Even a jelly midway through its stroke has room to flex.
        let squeeze = (1.15 * rx.kick * self.pulse).min(1.0);
        out.g[0] = [t, gain, swing, rx.beat_s / 1024.0];
        self.tubes.begin();
        for (i, a) in self.animals.iter_mut().enumerate() {
            if rx.dropped || a.age > 4.5 - 1.9 * rx.calm + 2.0 * a.seed {
                a.age = 0.0;
            }
            let prev = a.age;
            a.age += dt;
            if prev < 0.22 && a.age >= 0.22 {
                a.wave = 0.0;
            }
            a.wave += dt;
            let sz = a.size * self.size;
            let stroke = if a.age < 0.22 { smooth01(a.age / 0.22) } else { (-3.0 * (a.age - 0.22)).exp() };
            let swim = (0.65 * stroke * self.pulse + 0.1 * rx.bass_fast).min(0.72);
            let con = swim + (1.0 - swim) * squeeze;
            // The base follows the bell exactly. Successive sections lag
            // behind it, carrying the contraction down the filaments.
            a.trail[0] = con;
            for j in 1..4 {
                a.trail[j] = follow(a.trail[j], a.trail[j - 1], 10.0, 10.0, dt);
            }
            let axis = mesh::norm([
                (t * 0.3 + a.seed * 6.0).sin() * 0.25 + swing * 0.15,
                1.0,
                (t * 0.23 + a.seed * 4.0).cos() * 0.15,
            ]);
            if prev < 0.22 {
                a.v = add(a.v, mul(axis, sz * 1.3 * self.pulse * (a.age.min(0.22) - prev) / 0.22));
            }
            a.v = mesh::lerp3(a.v, [swing * 0.25, -0.05, 0.0], 1.0 - (-dt * 0.9).exp());
            a.p = add(a.p, mul(a.v, dt));
            // Bound the extra ascent even under closely spaced kicks.
            a.lift = follow(a.lift, 0.8 * sz * squeeze, 12.0, 4.5, dt);
            a.p[1] += a.lift * dt;
            a.p[2] = a.p[2].clamp(3.0, 28.0);
            let half = (a.p[2] + 12.0) * 0.48;
            let visible = smooth01((9.0 + half + sz - a.p[1]) / sz) * smooth01((half * 2.2 - a.p[0].abs()) / sz);
            let light = if i < n { visible * self.glow } else { 0.0 };
            let rot = super::xf::from_to([0.0, 1.0, 0.0], axis);
            let hue = a.hue + rx.beat_s / 1024.0;
            out.draws.push(Draw {
                mesh: 1,
                xf: Xf::trs(a.p, rot, [sz; 3]),
                p: [1.0, con, hue, t + a.seed * 10.0],
                e: [a.seed, light * gain * 1.3, 0.0, 0.0],
                add: true,
            });
            // Match bell() in jellyfish.wgsl at v=1, just inside the frill.
            let rim = 1.3_f32.sin() * sz * 0.92;
            let top = 1.3_f32.cos() * sz;
            for j in 0..9 {
                let arm = j >= 6;
                let k = j as f32;
                let angle = if arm { (k - 6.0) * TAU / 3.0 + 0.5 } else { k * TAU / 6.0 };
                let (sn, cs) = angle.sin_cos();
                let radius = if arm { rim * 0.18 } else { rim };
                let length = sz * self.tentacle * if arm { 2.2 } else { 4.2 + 1.2 * h(i as i32 * 16 + j, 3) };
                self.tubes.curve(|u| {
                    let along = 3.0 * u;
                    let segment = (along as usize).min(2);
                    let flex = a.trail[segment] + (a.trail[segment + 1] - a.trail[segment]) * (along - segment as f32);
                    let r = radius * (1.0 - 0.3 * flex);
                    let y = top * (1.0 + 0.2 * flex) - 0.25 * sz * flex + if arm { 0.15 * sz } else { 0.0 };
                    let wave = 0.25 * (-((u - a.wave * 0.9) / 0.15).powi(2)).exp();
                    let l = length * u;
                    let bend = (t * 1.6 - u * 5.0 + k * 1.3 + a.seed * 7.0).sin() * (0.08 + wave) * l;
                    let side = (t * 1.2 - u * 4.0 + k * 2.1).cos() * 0.06 * l;
                    let offset = m3_apply(&rot, [cs * r + bend, y - l, sn * r + side]);
                    let mut pos = add(add(a.p, offset), mul(a.v, -l * u * 0.35));
                    pos[1] -= 0.25 * a.lift * u;
                    // Keep long trailing tips behind the near plane of the school.
                    pos[2] = pos[2].max(-2.0);
                    let radius = if arm {
                        0.05 * (1.0 - 0.6 * u) * (1.0 + 0.4 * (u * 30.0 + k).sin())
                    } else {
                        0.012 * (1.0 - 0.5 * u)
                    };
                    Point {
                        pos,
                        radius: radius * sz,
                        hue: hue + u * 0.08 + if arm { 0.12 } else { 0.0 },
                        light: (1.0 - u * 0.85) * light * if arm { 0.55 } else { 0.8 },
                    }
                });
            }
            if visible <= 0.0 {
                self.seed += 1;
                *a = spawn(self.seed, false);
            }
        }
        out.draws.push(Draw { add: true, ..Draw::at(0, [0.0; 3], [0.0; 4]) });
        // Off by default. Fade the whole fixed field when the knob moves.
        if self.snow > 0.0 {
            for i in 0..5000 {
                let y = (h(i, 1) * 48.0 - t * 0.3).rem_euclid(48.0) - 15.0;
                out.glow(
                    [(h(i, 2) - 0.5) * 80.0 + swing * 2.0, y, h(i, 3) * 55.0],
                    0.055 + 0.1 * h(i, 4),
                    mul([0.62, 0.82, 1.0], self.snow * gain * 0.22),
                );
            }
        }
    }
}
