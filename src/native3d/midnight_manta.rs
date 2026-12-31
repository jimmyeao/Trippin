//! An undulating wing disc, two rolled cephalic fins and a trailing whip.
//! Geometry stays in body space. Orbit the camera to follow the banking ray.
use super::{
    mesh::MeshData,
    rx::Rx,
    show::{Cam, Frame, Geometry, Pal, Show},
    stage::{formation, param},
};
use crate::showparams::ParamDef;
use std::f32::consts::TAU;

pub struct MidnightManta {
    stroke: f32,
    bank: f32,
    distance: f32,
}

impl Default for MidnightManta {
    fn default() -> Self {
        Self { stroke: 1., bank: 1., distance: 1. }
    }
}

impl Show for MidnightManta {
    fn geometry(&self) -> Geometry { Geometry::Strips }
    fn shader(&self) -> &'static str { "midnight_manta.wgsl" }
    fn build(&mut self) -> Vec<MeshData> { Vec::new() }

    fn params(&self) -> Vec<ParamDef> {
        vec![
            param("stroke", "Fin stroke", 0.45, 1.35, 1.),
            param("bank", "Bank", 0., 1.4, 1.),
            param("distance", "Camera distance", 0.85, 1.25, 1.),
        ]
    }

    fn set_params(&mut self, v: &[f32]) {
        if let [stroke, bank, distance] = *v {
            self.stroke = stroke;
            self.bank = bank;
            self.distance = distance;
        }
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, _dt: f32, out: &mut Frame) {
        let t = rx.clk * (TAU / 64.);
        let glide = rx.clk_mh * (TAU / 32.);
        let [_, side, high, dive] = formation(rx.beat_s);
        let portrait = ((1.18 - out.aspect) / 0.6).clamp(0., 1.);
        let yaw = self.bank * (0.39 * t.sin() + 0.58 * side - 0.55 * dive);
        let pitch = 0.85 + 0.43 * high - 0.45 * side + 0.14 * glide.cos();
        // Counter the bank in portrait so a turn never lays the whole
        // wingspan across the short axis of the display.
        let roll = 1.09 * portrait + 0.64 * portrait * yaw
            + self.bank * (0.15 * glide.sin() - 0.18 * dive);
        let dist = self.distance * (9.9 + 7.1 * portrait + 0.48 * t.cos() + 1.04 * high);
        let aim = [0.74 * (2. * t).sin(), 0.32 * glide.sin(), 0.55];
        let forward = dist * pitch.cos();
        out.cam = Cam {
            pos: [aim[0] + forward * yaw.sin(), aim[1] + dist * pitch.sin(), aim[2] - forward * yaw.cos()],
            look: aim,
            fov: 38.,
        };
        // Rotate around the view axis, including when nearly overhead.
        out.up = [
            roll.sin() * yaw.cos() - roll.cos() * pitch.sin() * yaw.sin(),
            roll.cos() * pitch.cos(),
            roll.sin() * yaw.sin() + roll.cos() * pitch.sin() * yaw.cos(),
        ];
        let lift = self.stroke * (0.64 + 0.44 * rx.bass_slow + 0.19 * rx.bass_fast);
        out.g[0] = [rx.clk_bass * (TAU / 8.), glide, t, lift];
        out.g[1] = [out.aspect, rx.kick, rx.mid_slow, rx.clk_high * (TAU / 16.)];
        let [r, g, b] = pal.hue(0.59 + 0.087 * t.sin());
        out.g[2] = [r*r, g*g, b*b, rx.impact];
        for i in 0..24 {
            out.g[3 + i][0] = rx.spec_at(i as f32 / 23.);
        }
        out.strips(4, 1, [0.; 4], false);
        // Each instance joins neighbouring rings of the same surface.
        for (part, sections, around, count) in [(1, 144, 72, 1), (2, 52, 12, 1), (3, 30, 20, 2)] {
            out.strips(2 * (around + 1), sections * count,
                [part as f32, sections as f32, around as f32, 0.], false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stroke_follows_bass_without_jolting_the_camera_or_changing_topology() {
        let mut show = MidnightManta::default();
        let mut out = Frame::default();
        let pal = Pal(Vec::new());
        let mut rx = Rx::default();
        for aspect in [9. / 16., 16. / 9.] {
            out.aspect = aspect;
            for beat in [0., 16., 32., 48., 64.] {
                rx.beat_s = beat;
                rx.clk = beat;
                rx.bass_fast = 0.;
                out.begin();
                show.frame(&rx, &pal, 0., &mut out);
                let (eye, up, lift) = (out.cam.pos, out.up, out.g[0][3]);
                assert!((up.iter().map(|x| x*x).sum::<f32>() - 1.).abs() < 1e-5);
                let strips = out.strips.clone();
                rx.bass_fast = 1.;
                out.begin();
                show.frame(&rx, &pal, 0., &mut out);
                assert!(out.g[0][3] > lift);
                assert_eq!((out.cam.pos, out.up), (eye, up));
                assert_eq!(out.strips, strips);
                assert_eq!(out.draws.len(), 4);
            }
        }
    }
}
