//! Two film intersections per bubble. Only the droplets need stored GPU state.
use super::lit::h;
use super::maps::Map;
use super::mesh::MeshData;
use super::mesh::{V3, add, mul, sub};
use super::particles::Burst;
use super::rx::{Rx, follow};
use super::show::{Cam, Frame, Geometry, Pal, Screen, Show};
use super::stage::param;
use crate::showparams::ParamDef;
use std::f32::consts::TAU;

pub struct Bubbles {
    knobs: [f32; 6],
    state: State,
}
#[derive(Default)]
struct State {
    bubbles: [[Bubble; 32]; 2],
    sequence: i32,
    event: i32,
    bass: f32,
    clock: super::rx::ClkAcc,
    last: Option<f32>,
}
impl Default for Bubbles {
    fn default() -> Self {
        Self { knobs: [40.0, 1.0, 1.0, 1.0, 1.0, 1.0], state: Default::default() }
    }
}
#[derive(Default, Clone, Copy)]
struct Bubble {
    p: V3,
    v: V3,
    r: f32,
    seed: f32,
    pop: f32,
    age: f32,
}
impl Bubble {
    fn spawn(&mut self, sequence: &mut i32, anywhere: bool) {
        *sequence += 1;
        let k = *sequence;
        let z = 3. + 19. * h(k, 2).powi(2);
        *self = Self {
            p: [(h(k, 1) - 0.5) * (6. + z * 1.1), if anywhere { h(k, 3) * 11. - 1. } else { -2.5 - h(k, 4) * 2. }, z],
            r: 0.3 + 1.1 * h(k, 5).powi(2),
            seed: h(k, 6),
            age: if anywhere { 1. } else { 0. },
            ..Default::default()
        };
    }
}
impl Show for Bubbles {
    fn shader(&self) -> &'static str {
        "bubbles.wgsl"
    }
    fn geometry(&self) -> Geometry {
        Geometry::Screen
    }
    fn screens(&self) -> &'static [Screen] {
        &[Screen::Sky, Screen::Sprites]
    }
    fn images(&self) -> &'static [Map] {
        &[Map::Studio, Map::Neon]
    }
    fn particle_counts(&self) -> &'static [u32] {
        &[16384]
    }
    fn build(&mut self) -> Vec<MeshData> {
        Vec::new()
    }
    fn params(&self) -> Vec<ParamDef> {
        vec![
            param("count", "Bubbles", 8.0, 64.0, 40.0),
            param("size", "Size", 0.5, 2.0, 1.0),
            param("wobble", "Wobble", 0.0, 2.5, 1.0),
            param("pops", "Pops", 0.0, 1.0, 1.0),
            param("film", "Film colour", 0.0, 1.5, 1.0),
            param("current", "Current", 0.0, 2.5, 1.0),
        ]
    }
    fn set_params(&mut self, v: &[f32]) {
        if let Ok(knobs) = v.try_into() {
            self.knobs = knobs;
        }
    }
    fn cut_in(&mut self) {
        self.state = State::default();
    }
    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        let [count, size, wobble, pops, film, current] = self.knobs;
        let dt = dt.clamp(0.0001, 0.05);
        let s = &mut self.state;
        super::scenery::globals(rx, pal, out);
        let t = s.clock.step(rx.clk, 1.);
        let rate = s.last.replace(t).map_or(0., |prev| ((t - prev) / dt).clamp(0., 6.));
        s.bass = follow(s.bass, rx.bass_fast, 16., 3.5, dt);
        let n = count.round().clamp(8., 64.) as usize;
        let x = (rx.beat_s * TAU / 256.).sin() * 1.2;
        out.cam = Cam { pos: [x, 4., -4.], look: [x, 4.6, 8.], fov: 52. };
        out.sprites = n as u32;
        let gain = rx.gain(0.85, 1.2);
        out.g[0] = [t * 0.6, film, gain, wobble * (0.03 + 0.16 * s.bass)];
        let stretch = 0.10 * (1.4 * rx.kick).min(1.) * wobble.min(1.);
        out.g[1] = [out.aspect, 0.8 + 0.4 * rx.lum, stretch, 0.];
        for k in 0..4 {
            let a = t * 0.02 + k as f32 * 1.7;
            out.g[20 + k] = [
                a.sin() * 1.1,
                (a * 1.3).cos() * 0.5,
                0.5 + 0.2 * (a * 2. + k as f32).sin(),
                k as f32 * 0.27 + rx.beat_s / 512.,
            ];
        }
        let drops = &mut out.fields[0];
        drops.gravity = [0., -6., 0.];
        drops.gain = gain * 0.8;
        drops.streak = 0.03;
        let bubbles = s.bubbles.as_flattened_mut();
        if s.sequence == 0 {
            for b in bubbles.iter_mut() {
                b.spawn(&mut s.sequence, true);
            }
        }
        // Choose a visible film in the current shot, even on the first frame.
        let mut hits = 0;
        if rx.kick_onset && rx.calm < 0.5 {
            s.event += 1;
            if h(s.event, 33) < pops {
                hits = 1;
            }
        }
        if rx.dropped && pops > 0. {
            hits = 6;
        }
        for _ in 0..hits {
            s.event += 1;
            let mut best = None;
            let mut score = f32::INFINITY;
            for (i, b) in bubbles[..n].iter().enumerate() {
                if b.pop > 0. || b.age < 0.35 {
                    continue;
                }
                let z = b.p[2] + 4.;
                let u = (b.p[0] - x) / (z * out.aspect);
                let v = (b.p[1] - 4.) / z - 0.05;
                let d = u * u + v * v + 0.05 * h(s.event, 50 + i as i32);
                if u.abs() < 0.39 && v.abs() < 0.39 && d < score {
                    score = d;
                    best = Some(i);
                }
            }
            let Some(i) = best else {
                break;
            };
            let b = &mut bubbles[i];
            b.pop = 0.001;
            drops.burst(Burst {
                at: b.p,
                count: 140,
                speed: 2.2 + b.r * size,
                size: 0.018,
                life: 0.7,
                colour: [1.2, 1.25, 1.4],
                drag: 1.4,
                inherit: b.v,
                ..Default::default()
            });
        }
        let swing = (rx.beat_s * TAU / 128.).sin();
        let speed = current * (0.35 + 0.25 * rate);
        let decay = (-5.5 * dt).exp();
        for (i, b) in bubbles.iter_mut().enumerate() {
            let [px, py, pz] = b.p;
            if rx.kick_onset {
                // Project the source low in the shot at each film's depth. Even films
                // entering from below get lift, and none are kicked towards the lens.
                let depth = pz + 4.;
                let dx = px - x;
                let dy = (py - (4. - 0.28 * depth)).max(0.) + 1.;
                let push = (0.25 * depth).min(4.) / dx.hypot(dy);
                b.v[0] += dx * push;
                b.v[1] += dy * push;
            }
            let want = [
                ((py * 0.35 + t * 0.13 + b.seed * 6.).sin() * 0.8 + swing * 0.6) * speed,
                current * (0.35 + 0.25 * b.seed + 1.2 * s.bass),
                ((px * 0.3 + t * 0.11).cos() * 0.3 + (4. - pz).max(0.)) * speed,
            ];
            // Integrate the decaying excess velocity exactly so a kick travels
            // the same distance at 30 and 120 fps.
            let excess = sub(b.v, want);
            b.p = add(b.p, add(mul(want, dt), mul(excess, (1. - decay) / 5.5)));
            b.v = add(want, mul(excess, decay));
            b.p[2] = b.p[2].max(3.);
            b.age += dt;
            if b.pop > 0. {
                b.pop += dt * 5.;
            }
            let span = 6. + b.p[2] * 0.8;
            if b.p[1] > 12. || b.pop >= 1.5 || b.p[0].abs() > span {
                b.spawn(&mut s.sequence, false);
            }
            // Reserve room for the full stretch even at rest so the cap
            // doesn't cancel the kick on the largest films.
            let fade = super::lit::smooth01(b.age * 2.5)
                * super::lit::smooth01(12. - b.p[1])
                * super::lit::smooth01(span - b.p[0].abs());
            let radius = (b.r * size).min(0.26 * (b.p[2] + 4.)) * fade;
            out.g[32 + i] = [b.p[0], b.p[1], b.p[2], radius];
            out.g[96 + i / 2][2 * (i % 2)] = b.seed;
            out.g[96 + i / 2][2 * (i % 2) + 1] = b.pop.min(1.);
        }
    }
}
