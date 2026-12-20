//! radar_3d: a four-bar sweep across a live polar spectrum. Its
//! phosphor trail picks out moving contacts and the kick rings run
//! independently of the sweep (RadarShow.cs, Scope.shader).

use std::f32::consts::TAU;

use super::lit::smooth01;
use super::mesh::{self, MeshData};
use super::rx::{ClkAcc, Rx};
use super::show::{CamRig, Draw, Frame, Pal, Show};
use super::stage::{self, BeamStyle, param};
use super::xf::{I3, Xf};
use crate::showparams::ParamDef;

const RADIUS: f32 = 24.0;
const RIM: f32 = RADIUS * 1.06;

// TrippinCommon.THash at integer coordinates. Scope floors its salts.
fn hash(i: u32, salt: u32) -> f32 {
    let v = i.wrapping_mul(1597334673) ^ salt.wrapping_mul(3812015801);
    let n = v.wrapping_mul(1597334673);
    let n = (n ^ (n >> 16)).wrapping_mul(2246822519);
    ((n ^ (n >> 13)) & 0xffffff) as f32 / 16777216.0
}

pub struct Radar {
    rig: CamRig,
    drift: ClkAcc,
    radii: [f32; 4],
    ages: [f32; 4],
    height: f32,
    ring_speed: f32,
    hue: f32,
    zoom: f32,
}

impl Default for Radar {
    fn default() -> Self {
        Self {
            rig: CamRig::default(),
            drift: ClkAcc::default(),
            radii: [-1.0; 4],
            ages: [0.0; 4],
            height: 1.0,
            ring_speed: 1.0,
            hue: 0.4,
            zoom: 1.0,
        }
    }
}

impl Radar {
    fn spawn(&mut self) {
        // Furthest out is faintest. A slow Ring speed must never block
        // the next kick just because all four echoes are still travelling.
        let mut slot = 0;
        for i in 0..4 {
            if self.radii[i] < 0.0 {
                slot = i;
                break;
            }
            if self.radii[i] > self.radii[slot] {
                slot = i;
            }
        }
        self.radii[slot] = 0.04;
        self.ages[slot] = 0.0;
    }
}

impl Show for Radar {
    fn shader(&self) -> &'static str {
        "stage.wgsl"
    }

    fn build(&mut self) -> Vec<MeshData> {
        vec![
            mesh::polar_disc(RADIUS * 1.04, 192, 1),
            mesh::quad_up(1.0, 1.0),
            mesh::plane(120.0, 36.0),
        ]
    }

    fn params(&self) -> Vec<ParamDef> {
        vec![
            param("height", "Bar height", 0.3, 2.5, 1.0),
            param("ringspeed", "Ring speed", 0.3, 2.5, 1.0),
            param("hue", "Colour", 0.0, 1.0, 0.4),
            param("zoom", "Camera distance", 0.5, 2.0, 1.0),
        ]
    }

    fn set_params(&mut self, v: &[f32]) {
        if let [height, ring_speed, hue, zoom] = *v {
            self.height = height;
            self.ring_speed = ring_speed;
            self.hue = hue;
            self.zoom = zoom;
        }
    }

    fn cut_in(&mut self) {
        self.rig.snap();
        self.radii = [-1.0; 4];
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        let want = stage::kit_pose(rx, 44.0, 32.0, 1.0, 0.2);
        out.cam = stage::orbit(&mut self.rig, rx, dt, want, 0.0, self.zoom, RIM + 6.0);
        let gain = rx.gain(0.6, 1.5);
        let hue = self.hue + 0.08 * (rx.beat_s * (TAU / 64.0)).sin();
        // +Z is north. Keep a revolution exactly sixteen beats even
        // when Speed changes how quickly the contacts drift.
        let sweep = (rx.beat_s.rem_euclid(16.0) / 16.0 + 0.25) * TAU;
        let drift = self.drift.step(rx.clk, 1.0);
        out.g[0] = [hue, gain * 1.2, sweep, rx.bass_fast];
        if rx.kick_onset || rx.dropped {
            self.spawn();
        }
        out.g[2] = [0.0; 4];
        for (i, r) in self.radii.iter_mut().enumerate() {
            if *r < 0.0 {
                continue;
            }
            *r += dt * 0.5 * self.ring_speed;
            self.ages[i] += dt;
            if *r >= 1.0 {
                *r = -1.0;
            } else {
                out.g[2][i] = (1.0 - *r).powf(1.5) * smooth01(self.ages[i] / 0.09);
            }
        }
        out.g[1] = self.radii;
        for i in 0..96 {
            let sym = ((i as f32 + 0.5) / 48.0 - 1.0).abs();
            out.g[12 + i / 4][i % 4] = rx.spec_at(sym);
        }
        out.draws.push(Draw { add: true, ..Draw::at(0, [0.0; 3], [4.0, RADIUS, 0.0, 0.0]) });

        // Shade the twenty contacts on small coplanar patches instead of
        // evaluating all twenty distances and halos at every scope pixel.
        for i in 0..20 {
            let a = hash(i, 1) * TAU + drift * 0.02 * (hash(i, 2) - 0.5);
            let rho = (0.16 + 0.68 * hash(i, 3)) * RADIUS;
            let pos = [rho * a.cos(), 0.0, rho * a.sin()];
            let lvl = rx.spec_at(hash(i, 4));
            let size = 0.012 + 0.024 * lvl;
            let persistence = (-1.1 * (sweep - a).rem_euclid(TAU)).exp();
            let c = pal.at(hue + 0.5 + 0.3 * hash(i, 5));
            let span = (size * 2.8 + 0.02) * 2.0;
            out.draws.push(Draw {
                mesh: 1,
                xf: Xf::trs(pos, I3, [span * RADIUS, 1.0, span * RADIUS]),
                p: [5.0, size, lvl, span],
                e: [c[0], c[1], c[2], 0.08 + persistence],
                add: true,
            });
        }
        let lift = (1.0 - 0.35 * rx.tension) * (1.0 + 0.6 * rx.impact);
        let style = BeamStyle { spread: 0.0, core: 14.0, smoke: 0.35, fade: 0.97, hot: 0.25 };
        for i in 0..72 {
            // Scope's atan2 plot runs from -pi to pi. Match its bass end.
            let t = i as f32 / 72.0 - 0.5;
            let a = t * TAU;
            let sym = (2.0 * t).abs();
            let lvl = rx.spec_at(sym);
            let h = (0.8 + 11.0 * lvl) * lift * self.height;
            let foot = [a.cos() * RIM, 0.1, a.sin() * RIM];
            let c = pal.hue(self.hue + 0.3 * sym);
            stage::beam(out, foot, [foot[0], 0.1 + h, foot[2]], 0.16, c, gain * (0.3 + 1.1 * lvl), style);
        }
        stage::env(out, rx, pal, 2, 0.04);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slow_echoes_yield_to_a_new_strike() {
        let mut radar = Radar { radii: [0.2, 0.5, 0.8, 0.3], ..Radar::default() };
        radar.spawn();
        assert_eq!(radar.radii, [0.2, 0.5, 0.04, 0.3]);
        radar.cut_in();
        assert_eq!(radar.radii, [-1.0; 4]);
    }
}
