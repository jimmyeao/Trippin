//! A bar-long chase follows the sag of each string above the village.

use super::maps::Map;
use super::mesh::MeshData;
use super::rx::{Rx, follow};
use super::show::{Cam, Frame, Geometry, Pal, Screen, Show};
use super::stage::param;
use crate::showparams::ParamDef;
use std::f32::consts::TAU;

pub struct Winter {
    knobs: [f32; 6],
    state: State,
}
#[derive(Default)]
struct State {
    clock: super::rx::ClkAcc,
    fall: super::rx::ClkAcc,
    bass: f32,
    wind_x: f32,
    gust_speed: f32,
    swing: f32,
    swing_speed: f32,
    shove: f32,
    gust: f32,
    emphasis: f32,
}
impl Default for Winter {
    fn default() -> Self {
        Self { knobs: [1.0, 1.0, 1.0, 1.0, 1.0, 1.0], state: Default::default() }
    }
}

impl Show for Winter {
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
        &[Map::Village]
    }

    fn build(&mut self) -> Vec<MeshData> {
        Vec::new()
    }
    fn params(&self) -> Vec<ParamDef> {
        vec![
            param("amount", "Snow", 0.2, 1.0, 1.0),
            param("wind", "Wind", 0.0, 3.0, 1.0),
            param("gusts", "Gusts", 0.0, 2.0, 1.0),
            param("bulbs", "Bulbs", 0.0, 2.0, 1.0),
            param("pull", "Depth emphasis", 0.0, 1.0, 1.0),
            param("flake", "Flake size", 0.5, 2.5, 1.0),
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
        let [amount, wind, gusts, bulbs, pull, flake] = self.knobs;
        let dt = dt.clamp(0.0001, 0.05);
        let s = &mut self.state;
        super::scenery::globals(rx, pal, out);
        let calm = rx.calm > 0.5;
        let t = s.clock.step(rx.clk, 1.) * 0.75;
        // Change the rate of descent without rephasing flakes already in
        // flight, or speeding up the drift of the vortices and lights.
        s.bass = follow(s.bass, rx.bass_fast, 6., 3., dt);
        let fall = s.fall.step(rx.clk, 0.65 + 1.25 * s.bass) * 0.75;
        let dir = (rx.beat_s * TAU / 128.).sin();
        let x = dir * 1.2;
        out.cam = Cam { pos: [x, 1.7, -2.], look: [x, 2.3, 18.], fov: 52. };
        let breeze = 0.6 + 1.2 * dir;
        if rx.kick_onset {
            let impulse = gusts * breeze.signum();
            s.gust_speed = (s.gust_speed + 3.6 * impulse).clamp(-7., 7.);
            s.swing_speed = (s.swing_speed + 1.4 * impulse).clamp(-2.5, 2.5);
        }
        // Snow keeps the distance the gust carried it. The suspended
        // lights swing back through rest as a damped pendulum.
        let decay = (-6. * dt).exp();
        s.wind_x += dt * wind * breeze * (0.8 + 0.5 * rx.lum) + s.gust_speed * (1. - decay) / 6.;
        s.gust_speed *= decay;
        let (sin, cos) = (8. * dt).sin_cos();
        let damp = (-3.5 * dt).exp();
        let quadrature = (s.swing_speed + 3.5 * s.swing) / 8.;
        let swing = damp * (s.swing * cos + quadrature * sin);
        s.swing_speed = damp * 8. * (quadrature * cos - s.swing * sin) - 3.5 * swing;
        s.swing = swing;
        if rx.dropped {
            s.shove = 1.4;
        } else if rx.kick_onset && !calm {
            s.shove = s.shove.max(0.5);
        }
        s.shove = (s.shove - dt * 0.9).max(0.);
        s.gust = follow(s.gust, if calm { 0. } else { rx.bass_fast * 0.8 + s.shove }, 8., 1.5, dt);
        for g in 0..2 {
            let a = t * 0.07 + g as f32 * 3.1;
            out.g[20 + g] = [
                a.sin() * 8. + [-4., 4.][g],
                4. + (a * 1.3).sin() * 1.5,
                10. + g as f32 * 8. + (a * 0.8).cos() * 4.,
                gusts * s.gust * [1., -0.8][g],
            ];
        }
        let near = calm || rx.beat_s.rem_euclid(64.) < 32.;
        s.emphasis = follow(s.emphasis, if near { pull } else { -pull }, 1.2, 1.2, dt);
        let flakes = (9000. * amount).round();
        out.sprites = flakes as u32 + if bulbs > 0. { 132 } else { 0 };
        out.g[0] = [1., t, flake, rx.gain(0.85, 1.2)];
        out.g[1] = [flakes, s.wind_x, bulbs, rx.beat_s / 512.];
        out.g[22] = [rx.beat_s / 4., s.swing, fall, 0.78 + 0.38 * s.bass];
        out.g[27] = [1.1 * (0.9 + 0.15 * rx.lum), 0.8 + 0.6 * rx.high_fast, 0.05, s.emphasis];
    }
}
