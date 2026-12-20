//! All three swarms spring outward together. A slower front travels through one.

use super::maps::Map;
use super::mesh::MeshData;
use super::rx::{Rx, follow};
use super::show::{Cam, Frame, Geometry, Pal, Screen, Show};
use super::stage::param;
use crate::showparams::ParamDef;
use std::f32::consts::TAU;

pub struct Fireflies {
    knobs: [f32; 6],
    state: State,
}
#[derive(Default)]
struct State {
    clock: super::rx::ClkAcc,
    breath: f32,
    lift: f32,
    emphasis: f32,
    displacement: f32,
    velocity: f32,
    waves: [[f32; 4]; 4],
}
impl Default for Fireflies {
    fn default() -> Self {
        Self { knobs: [1.0, 1.0, 1.0, 1.0, 1.0, 0.0], state: Default::default() }
    }
}

impl Show for Fireflies {
    fn shader(&self) -> &'static str {
        "clearing.wgsl"
    }
    fn geometry(&self) -> Geometry {
        Geometry::Screen
    }
    fn screens(&self) -> &'static [Screen] {
        &[Screen::Sky, Screen::Cutout]
    }
    fn images(&self) -> &'static [Map] {
        &[Map::Forest]
    }

    fn build(&mut self) -> Vec<MeshData> {
        Vec::new()
    }
    fn params(&self) -> Vec<ParamDef> {
        vec![
            param("amount", "Fireflies", 0.2, 1.0, 1.0),
            param("gather", "Gather", 0.0, 2.0, 1.0),
            param("waves", "Wave motion", 0.0, 2.0, 1.0),
            param("pull", "Depth emphasis", 0.0, 1.0, 1.0),
            param("size", "Size", 0.5, 2.5, 1.0),
            param("palMix", "Colour", 0.0, 1.0, 0.0),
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
        let [amount, gather, waves, pull, size, pal_mix] = self.knobs;
        let dt = dt.clamp(0.0001, 0.05);
        let s = &mut self.state;
        super::scenery::globals(rx, pal, out);
        let calm = rx.calm > 0.5;
        let t = s.clock.step(rx.clk, 1.) * 0.9;
        s.breath = follow(s.breath, if calm { 0. } else { rx.bass_fast }, 14., 3., dt);
        s.lift = follow(s.lift, rx.mid_fast, 10., 2.5, dt);
        // The spring is linear, so we can solve it once and project the
        // displacement along each fly's own fixed direction in the shader.
        if rx.kick_onset {
            s.velocity = (s.velocity + 5.).min(6.);
        }
        let slope = s.velocity + 10. * s.displacement;
        let decay = (-10. * dt).exp();
        s.displacement = (s.displacement + slope * dt) * decay;
        s.velocity = (s.velocity - 10. * slope * dt) * decay;
        out.g[28] = [s.displacement, 1. + 0.32 * rx.kick, 0., 0.];
        let x = (rx.beat_s * TAU / 128.).sin() * 1.5;
        out.cam = Cam { pos: [x, 1.5, -2.], look: [x, 2.4, 18.], fov: 52. };
        out.sprites = (1200. * amount).round() as u32;
        for k in 0..3 {
            let a = t * 0.05 + k as f32 * 2.1;
            out.g[20 + k] = [
                (a * 1.3).sin() * 7. + (k as f32 - 1.) * 6.,
                1.6 + (a * 0.9 + k as f32).sin() * 0.8,
                14. + a.cos() * 7. + k as f32 * 4.,
                0.,
            ];
        }
        // A slot with zero age is unused. The oldest front gives way on busy tracks.
        for wave in &mut s.waves {
            if wave[3] > 0. {
                wave[3] += dt * (1.2 + 0.4 * waves);
            }
        }
        if waves > 0. && (rx.dropped || (rx.kick_onset && !calm)) {
            let first = rx.beat_s.floor().rem_euclid(3.) as usize;
            for j in 0..if rx.dropped { 3 } else { 1 } {
                s.waves.rotate_right(1);
                s.waves[0] = out.g[20 + (first + j) % 3];
                s.waves[0][3] = 0.001;
            }
        }
        out.g[23..27].copy_from_slice(&s.waves);
        let near = calm || rx.beat_s.rem_euclid(64.) < 32.;
        s.emphasis = follow(s.emphasis, if near { pull } else { -pull }, 1.2, 1.2, dt);
        out.g[0] = [0., t, size, rx.gain(0.8, 1.25)];
        out.g[1] = [(gather * (0.08 + 0.5 * s.breath)).min(1.), 1.6 * s.lift, pal_mix, waves];
        out.g[27] = [1.5 * (0.85 + 0.2 * rx.lum), 0.4, 0.10, s.emphasis];
    }
}
