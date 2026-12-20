//! pillars_3d: a fixed 15 by 15 field of light. The bass wave travels
//! outwards, the mids cut across it and the drop lifts a single front
//! through the field (PillarsShow.cs).

use std::f32::consts::TAU;

use super::lit::smooth01;
use super::mesh::{self, MeshData};
use super::rx::{ClkAcc, Rx};
use super::show::{Cam, CamRig, Frame, Pal, Show};
use super::stage::{self, BeamStyle, param};
use crate::showparams::ParamDef;

pub struct Pillars {
    rig: CamRig,
    travel: ClkAcc,
    drop_age: f32,
    hue_base: f32,
    depth: f32,
    kick_lift: f32,
    drop_wave: f32,
    haze_amt: f32,
    zoom: f32,
}

impl Default for Pillars {
    fn default() -> Self {
        Self {
            rig: CamRig::default(),
            travel: ClkAcc::default(),
            drop_age: 3.0,
            hue_base: 0.62,
            depth: 1.0,
            kick_lift: 1.0,
            drop_wave: 1.0,
            haze_amt: 1.0,
            zoom: 1.0,
        }
    }
}

impl Show for Pillars {
    fn shader(&self) -> &'static str {
        "stage.wgsl"
    }

    fn build(&mut self) -> Vec<MeshData> {
        vec![mesh::plane(120.0, 30.0)]
    }

    fn params(&self) -> Vec<ParamDef> {
        vec![
            param("huebase", "Colour", 0.0, 1.0, 0.62),
            param("depth", "Wave depth", 0.2, 2.0, 1.0),
            param("kicklift", "Kick lift", 0.0, 3.0, 1.0),
            param("dropwave", "Drop wave", 0.0, 2.0, 1.0),
            param("hazeamt", "Haze", 0.0, 3.0, 1.0),
            param("zoom", "Camera distance", 0.5, 2.0, 1.0),
        ]
    }

    fn set_params(&mut self, v: &[f32]) {
        if let [hue_base, depth, kick_lift, drop_wave, haze_amt, zoom] = *v {
            self.hue_base = hue_base;
            self.depth = depth;
            self.kick_lift = kick_lift;
            self.drop_wave = drop_wave;
            self.haze_amt = haze_amt;
            self.zoom = zoom;
        }
    }

    fn cut_in(&mut self) {
        self.rig.snap();
        self.drop_age = 3.0;
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        let (tn, imp) = (rx.tension, rx.impact);
        let b = rx.cam_beat;
        let swing = 0.9 * (b * (TAU / 128.0)).sin();
        // Look across the rows from above their crests. Keep the pitch
        // through the build push and the Camera distance control.
        let r = 65.0 - 5.0 * tn + 3.0 * (b * (TAU / 64.0)).sin();
        let pitch = 27.0 + 1.5 * (b * (TAU / 48.0)).sin();
        let y = 5.0 + r * pitch.to_radians().tan();
        let want = [swing.sin() * r, y, -swing.cos() * r];
        let (pos, look) = self.rig.step(want, [0.0, 5.0, 0.0], dt, 0.8);
        // The corners are 29.4 * sqrt(2) m out. Clamp after easing so
        // even the chord between two diagonal views clears them by 6 m.
        let zoom = self.zoom.max(48.0 / pos[0].hypot(pos[2]).max(0.001));
        out.cam = Cam { pos: mesh::lerp3(look, pos, zoom), look, fov: 52.0 };

        if rx.dropped {
            self.drop_age = 0.0;
        }
        self.drop_age = (self.drop_age + dt).min(3.0);
        // Start ten metres inside the centre so the first column grows in.
        let front = self.drop_age * 36.0 - 10.0;
        let clk = self.travel.step(rx.clk, 1.0);
        let phrase = rx.beat_s * (TAU / 64.0);
        let depth = (3.0 + 11.0 * rx.bass_slow.clamp(0.0, 1.0) + 7.0 * rx.bass_fast) * self.depth;
        let p1 = clk * 0.09 + 1.6 * phrase.sin();
        let p2 = clk * 0.06 - 1.2 * (phrase * 0.5).sin();
        let hue = self.hue_base + 0.05 * (phrase * 0.5).sin();
        let level = (0.75 + 0.25 * rx.calm) * (1.0 - 0.4 * tn) * (1.0 + 0.7 * imp);
        let intensity = 0.5 * level * (0.6 + 0.6 * rx.intensity);
        let style = BeamStyle { spread: 0.0, core: 14.0, smoke: 0.4, fade: 0.75, hot: 0.15 };
        for i in 0..225 {
            let x = ((i % 15) as f32 - 7.0) * 4.2;
            let z = ((i / 15) as f32 - 7.0) * 4.2;
            let d = x.hypot(z);
            let radial = 0.5 + 0.5 * (d * 0.34 - p1 * 2.0).sin();
            let cross = 0.5 + 0.5 * (x * 0.19 + z * 0.13 + p2 * 2.0).sin();
            let waves = depth * (0.65 * radial + (0.35 + 0.3 * rx.mid_fast) * cross);
            let mut h = (1.5 + waves + 4.0 * self.kick_lift * rx.kick * radial) * (1.0 - 0.75 * tn);
            let offset = (d - front) / 4.0;
            h += 16.0 * self.drop_wave * (-offset * offset).exp() * (1.0 - self.drop_age / 3.0);
            let c = pal.hue(hue + d * 0.012 + radial * 0.08);
            // Shorten the foreground before it can hide the next rows.
            // stage::beam also fades the light from 14 to 5 m in plan
            // view, including the reflection, regardless of eye height.
            let dist = (x - out.cam.pos[0]).hypot(z - out.cam.pos[2]);
            let height = h.max(0.3) * smooth01((dist - 6.0) / 24.0);
            stage::beam(out, [x, 0.0, z], [x, height, z], 0.1, c, intensity, style);
        }
        out.mirror_floor(0.0, 130.0, 0.3);
        stage::haze(out, rx, pal, 0, [
            ([0.0, 9.0, 10.0], 0.3, 0.07 * self.haze_amt),
            ([0.0, 9.0, -16.0], 0.5, 0.05 * self.haze_amt),
        ]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagonal_cut_in_fades_the_nearest_corner_even_from_above() {
        let mut show = Pillars { zoom: 0.5, ..Pillars::default() };
        let mut rx = Rx::default();
        rx.cam_beat = (TAU / 8.0 / 0.9).asin() * 128.0 / TAU;
        let mut f = Frame::default();
        show.frame(&rx, &Pal(vec![[1.0; 3]; 8]), 1.0 / 60.0, &mut f);
        let [x, y, z] = f.cam.pos;
        let pitch = (y - f.cam.look[1]).atan2(x.hypot(z)).to_degrees();
        assert!((25.0..30.0).contains(&pitch));
        let near = f.beams[14];
        let distance = (near.start[0] - x).hypot(near.start[2] - z);
        assert!((6.0..7.0).contains(&distance));
        assert!(near.colour[3] < 0.1 * f.beams[112].colour[3]);
        assert!(near.end[1] < 0.01);
    }
}
