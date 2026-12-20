//! A kick opens valves. Only the resulting column heights light the smoke and floor.
use super::mesh::MeshData;
use super::particles::Burst;
use super::rx::{Rx, follow};
use super::show::{Cam, Frame, Geometry, Pal, Screen, Show};
use super::stage::param;
use crate::showparams::ParamDef;
use std::f32::consts::TAU;

pub struct Fire {
    knobs: [f32; 6],
    state: State,
}
#[derive(Default)]
struct State {
    want: [f32; 8],
    heights: [f32; 8],
    sparks: [f32; 8],
    smoke: [f32; 8],
    time: f32,
}
impl Default for Fire {
    fn default() -> Self {
        Self { knobs: [1.0, 8.0, 1.0, 1.0, 1.0, 1.0], state: Default::default() }
    }
}

impl Show for Fire {
    fn shader(&self) -> &'static str {
        "fire.wgsl"
    }
    fn geometry(&self) -> Geometry {
        Geometry::Screen
    }
    fn screens(&self) -> &'static [Screen] {
        &[Screen::Sky]
    }

    fn particle_counts(&self) -> &'static [u32] {
        &[32768, 4096]
    }
    fn build(&mut self) -> Vec<MeshData> {
        Vec::new()
    }
    fn params(&self) -> Vec<ParamDef> {
        vec![
            param("height", "Flame height", 0.4, 2.0, 1.0),
            param("jets", "Jets", 2.0, 8.0, 8.0),
            param("turb", "Turbulence", 0.4, 2.5, 1.0),
            param("heat", "Heat", 0.3, 2.5, 1.0),
            param("embers", "Embers", 0.0, 3.0, 1.0),
            param("smoke", "Smoke", 0.0, 3.0, 1.0),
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
        let [height, jets, turb, heat, embers, smoke] = self.knobs;
        let dt = dt.clamp(0.0001, 0.05);
        let s = &mut self.state;
        let n = jets.round().clamp(2., 8.) as usize;
        let sway = (rx.beat_s * TAU / 128.).sin();
        let distance = 28. * (1. + 0.45 * (height - 1.).max(0.));
        out.cam =
            Cam { pos: [sway * 6., 2.5, 14. - distance], look: [sway * 2., 7.5 * height.max(0.75), 14.], fov: 52. };
        let calm = rx.calm > 0.5;
        let beat = (rx.beat_s + 0.125).floor().rem_euclid(4.) as usize;
        s.time += dt * (0.8 + 0.9 * rx.lum);
        let gain = 0.8 + 0.45 * rx.lum;
        out.g[0] = [s.time, turb, 0.65 * heat * gain, n as f32];
        let [sparks, puffs] = &mut out.fields;
        sparks.gravity = [0., 3., 0.];
        sparks.gain = gain;
        sparks.crackle = 0.8;
        sparks.streak = 0.03;
        sparks.mirror = Some((0., 1.));
        puffs.gravity = [0.4, 1.2, 0.];
        puffs.gain = 0.11 * smoke * gain;
        puffs.smoke = true;
        for i in 0..8 {
            if i >= n {
                s.want[i] = 0.;
                s.heights[i] = 0.;
                out.g[4 + i] = [0.; 4];
                continue;
            }
            let x = -14. + 28. * i as f32 / (n - 1) as f32;
            let edge = i.min(n - 1 - i);
            let fire = match beat {
                0 => edge == 0,
                1 => edge == 1.min((n - 1) / 2),
                2 => edge >= 2.min((n - 1) / 2),
                _ => true,
            };
            if rx.dropped {
                s.want[i] = 20. * height;
            } else if rx.kick_onset && !calm && fire {
                s.want[i] = s.want[i].max((9. + 9. * rx.bass_fast) * height);
            }
            let pilot = if calm { 0.9 } else { 0.5 };
            s.want[i] = (s.want[i] * (-dt * 2.2).exp()).max(pilot);
            let h = follow(s.heights[i], s.want[i], 14., 4., dt);
            s.heights[i] = h;
            out.g[4 + i] = [x, 14., h, 1.6 + 0.08 * h];
            // Independent fractional emitters avoid starving the rightmost jets.
            // Don't bank emissions during a long breakdown.
            let burn = super::lit::smooth01((h - 1.) / 3.);
            s.sparks[i] += dt * embers * burn * (120. + 26. * h);
            let count = s.sparks[i].floor() as u32;
            s.sparks[i] -= count as f32;
            sparks.burst(Burst {
                at: [x, h * 0.6, 14.],
                count,
                speed: 3.,
                size: 0.09,
                life: 2.2,
                colour: [2.4, 0.9, 0.25],
                drag: 0.8,
                inherit: [0., 4. + h * 0.5, 0.],
                spread: 0.7,
                ..Default::default()
            });
            s.smoke[i] += dt * smoke * burn * 2.5;
            if s.smoke[i] >= 1. {
                s.smoke[i] -= 1.;
                puffs.burst(Burst {
                    at: [x, h * 1.1, 14.],
                    count: 1,
                    speed: 1.5,
                    size: 2.4,
                    life: 4.5,
                    drag: 0.6,
                    gravity: 0.3,
                    inherit: [0., 2., 0.],
                    spread: 0.6,
                    ..Default::default()
                });
            }
        }
        for k in 0..4 {
            let a = out.g[4 + 2 * k];
            let b = out.g[5 + 2 * k];
            let sum = a[2] + b[2];
            let g = (sum * 0.05).min(1.) * 0.5;
            out.g[20 + k] = [(a[0] * a[2] + b[0] * b[2]) / sum.max(0.001), a[2].max(b[2]) * 0.9, 14., 14.];
            out.g[24 + k] = [1.6 * g, 0.6 * g, 0.15 * g, 0.];
        }
    }
}
