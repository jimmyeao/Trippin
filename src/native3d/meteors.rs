//! The lake's far shore sits at eye level. Both views share one shower.
use super::lit::h;
use super::maps::Map;
use super::mesh::MeshData;
use super::mesh::{add, lerp3, mul, norm};
use super::particles::{Burst, Shape};
use super::rx::{Rx, follow};
use super::show::{Cam, Frame, Geometry, Pal, Screen, Show};
use super::stage::param;
use crate::showparams::ParamDef;
use std::f32::consts::TAU;

pub struct Meteors {
    knobs: [f32; 6],
    state: State,
}
#[derive(Default)]
struct State {
    sequence: i32,
    acc: f32,
    length: f32,
}
impl Default for Meteors {
    fn default() -> Self {
        Self { knobs: [1.0, 1.0, 1.0, 0.5, 1.0, 1.0], state: Default::default() }
    }
}

impl Show for Meteors {
    fn shader(&self) -> &'static str {
        "clearing.wgsl"
    }
    fn geometry(&self) -> Geometry {
        Geometry::Screen
    }
    fn screens(&self) -> &'static [Screen] {
        &[Screen::Sky]
    }
    fn images(&self) -> &'static [Map] {
        &[Map::Lake]
    }
    fn particle_counts(&self) -> &'static [u32] {
        &[65536]
    }
    fn build(&mut self) -> Vec<MeshData> {
        Vec::new()
    }
    fn params(&self) -> Vec<ParamDef> {
        vec![
            param("rate", "Meteors", 0.0, 3.0, 1.0),
            param("trail", "Trail length", 0.3, 2.5, 1.0),
            param("bright", "Brightness", 0.3, 2.0, 1.0),
            param("colour", "Colour", 0.0, 1.0, 0.5),
            param("fireballs", "Fireballs", 0.0, 2.0, 1.0),
            param("ripple", "Ripple", 0.0, 2.5, 1.0),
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
    fn frame(&mut self, rx: &Rx, _pal: &Pal, dt: f32, out: &mut Frame) {
        let [rate, trail, bright, colour, fireballs, ripple] = self.knobs;
        let dt = dt.clamp(0.0001, 0.05);
        let s = &mut self.state;
        let x = 0.6 * (rx.beat_s * TAU / 256.).sin();
        out.cam = Cam { pos: [x, 1.6, -2.], look: [x, 1.6, 18.], fov: 52. };
        out.g[0] = [2., 0., 0., 0.];
        out.g[27] = [1.1 * (0.92 + 0.12 * rx.lum), 0.9, 0., 0.];
        let field = &mut out.fields[0];
        field.mirror = Some((1.6, 2.2 * ripple));
        field.streak = 0.035;
        field.gain = rx.gain(0.85, 1.2);
        s.length = follow(s.length, rx.bass_fast, 10., 2., dt);
        let calm = rx.calm > 0.5;
        s.acc += dt * rate * if calm { 0.8 } else { 2. + 4. * rx.lum };
        let swing = (rx.beat_s * TAU / 128.).sin();
        let mut meteor = |strength: f32, ball: bool| {
            s.sequence += 1;
            let k = s.sequence;
            let r = |salt| h(k, salt);
            let strength = if strength > 0. { strength } else { 0.1 + 0.4 * r(7) };
            // Keep the radiant inside the photographed sky. A launch above
            // the top of the camera frustum was invisible for most of its life.
            let dx = (r(1) - 0.5) * 54.;
            let start = [-10. + 10. * swing + dx, 22. + 6. * r(2), 58. + 7. * r(3)];
            let dir = norm([dx * 0.045, -0.38 - 0.26 * r(4), 0.2 * r(5) - 0.1]);
            let speed = (18. + 12. * r(6)) * if ball { 0.7 } else { 1. };
            let life = (0.55 + 0.45 * r(8)) * if ball { 1.7 } else { 1. };
            let white = [1.3, 1.35, 1.6];
            let natural = if r(9) < 0.33 {
                [0.55, 1.6, 0.9]
            } else if r(9) < 0.66 {
                white
            } else {
                [1.7, 0.9, 0.4]
            };
            let col = mul(lerp3(white, natural, colour), bright * (1.5 + 2.5 * strength) * if ball { 2. } else { 1. });
            let size = if ball { 0.45 } else { 0.2 } * (0.6 + 0.6 * strength);
            field.burst(Burst {
                at: start,
                shape: Shape::Cone,
                speed,
                size,
                life,
                colour: col,
                drag: 0.,
                gravity: 0.,
                axis: mul(dir, -1.),
                spread: 0.,
                ghosts: 24,
                trail: 0.3 * trail * (0.6 + 0.8 * s.length) * if ball { 1.6 } else { 1. },
                cone: 0.001,
                ..Default::default()
            });
            if ball {
                // The head reaches the split point before the fragments ignite.
                let delay = (life * 0.65).min(7. / (-dir[1] * speed));
                field.burst(Burst {
                    at: add(start, mul(dir, speed * delay)),
                    count: 70,
                    shape: Shape::Cone,
                    speed: speed * 0.35,
                    size: 0.35,
                    life: 1.2,
                    colour: mul(col, 0.6),
                    drag: 0.6,
                    gravity: 0.,
                    axis: mul(dir, -1.),
                    spread: 0.6,
                    ghosts: 4,
                    trail: 0.12,
                    cone: 0.35,
                    delay,
                    ..Default::default()
                });
            }
        };
        if rate > 0. && rx.kick_onset && !calm {
            meteor(1., false);
            meteor(0.7, false);
        }
        if rx.dropped && fireballs > 0. {
            meteor(1., true);
            if fireballs > 1. {
                meteor(0.8, true);
            }
        }
        while s.acc >= 1. {
            s.acc -= 1.;
            meteor(0., false);
        }
        // Angular ridge heights sampled across HqLake, shared by the reflection.
        out.g[28] = [1., out.aspect, 0., 0.];
        out.g[29] = [0.40, 0.30, 0.24, 0.27];
        out.g[30] = [0.21, 0.16, 0.13, 0.20];
        out.g[31] = [0.28, 0.24, 0.28, 0.34];
    }
}
