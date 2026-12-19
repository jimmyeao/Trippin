//! eclipse_3d: the live spectrum as a wreath round an occulting sphere.
//! The sphere writes depth so the three glows behind it leave a dark
//! centre, even when the corona blooms on a drop (EclipseShow.cs).

use std::f32::consts::TAU;

use super::mesh::{self, MeshData};
use super::rx::{ClkAcc, Rx};
use super::show::{CamRig, Draw, Frame, Pal, Show};
use super::stage::{self, BeamStyle, param};
use crate::showparams::ParamDef;

pub struct Eclipse {
    rig: CamRig,
    spin: ClkAcc,
    corona: f32,
    spin_amt: f32,
    halo: f32,
    hue: f32,
    zoom: f32,
}

impl Default for Eclipse {
    fn default() -> Self {
        Self {
            rig: CamRig::default(),
            spin: ClkAcc::default(),
            corona: 1.0,
            spin_amt: 1.0,
            halo: 1.0,
            hue: 0.05,
            zoom: 1.0,
        }
    }
}

impl Show for Eclipse {
    fn shader(&self) -> &'static str {
        "stage.wgsl"
    }

    fn build(&mut self) -> Vec<MeshData> {
        vec![mesh::sphere(5.0, 96, 64), mesh::plane(120.0, 36.0)]
    }

    fn params(&self) -> Vec<ParamDef> {
        vec![
            param("corona", "Corona length", 0.3, 2.5, 1.0),
            param("spinamt", "Spin", 0.0, 3.0, 1.0),
            param("halo", "Halo", 0.3, 2.0, 1.0),
            param("hue", "Colour", 0.0, 1.0, 0.05),
            param("zoom", "Camera distance", 0.5, 2.0, 1.0),
        ]
    }

    fn set_params(&mut self, v: &[f32]) {
        if let [corona, spin_amt, halo, hue, zoom] = *v {
            self.corona = corona;
            self.spin_amt = spin_amt;
            self.halo = halo;
            self.hue = hue;
            self.zoom = zoom;
        }
    }

    fn cut_in(&mut self) {
        self.rig.snap();
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        let want = stage::kit_pose(rx, 40.0, 10.0, 0.3, 0.15);
        out.cam = stage::orbit(&mut self.rig, rx, dt, want, 10.0, self.zoom, 24.0);
        let centre = [0.0, 10.0, 0.0];
        let gain = rx.gain(0.6, 1.5);
        // Keep the ground below the streamers. Only the backlight sits
        // behind the disc, and none of the lights have a mirrored copy.
        out.mirror_floor(-18.0, 160.0, 0.0);
        out.draws.push(Draw::at(0, centre, [3.0, rx.lum, 0.0, 0.0]));
        let flare = (1.0 + 0.8 * rx.impact) * self.halo;
        for (z, size, hue, strength) in [
            (3.0, 30.0 * flare, 0.1, 0.9),
            (3.5, 18.0 * flare, 0.0, 1.1),
            (4.0, 11.0 * self.halo * (1.0 + 1.2 * rx.impact), 0.55, 0.8 + 1.6 * rx.impact),
        ] {
            let c = pal.at(hue).map(|v| v * v * gain * strength);
            out.glow([0.0, centre[1], z], size, c);
        }

        let phrase = rx.beat_s * (TAU / 64.0);
        let spin = 0.01 * self.spin.step(rx.clk, self.spin_amt) + 0.3 * self.spin_amt * phrase.sin();
        let tight = (1.0 - 0.35 * rx.tension) * self.corona;
        let style = BeamStyle { spread: 0.004, core: 14.0, smoke: 0.3, fade: 0.6, hot: 0.3 };
        for i in 0..96 {
            let a = i as f32 * (TAU / 96.0) + spin;
            let lvl = rx.spec_at((a * 0.5 + 0.2).sin().abs());
            let len = (2.5 + 11.0 * lvl + 3.0 * rx.bass_fast) * tight * if i % 3 == 0 { 1.4 } else { 1.0 };
            let dir = [a.cos(), a.sin(), 0.0];
            let start = mesh::add(centre, mesh::mul(dir, 5.15));
            let end = mesh::add(start, mesh::mul(dir, len));
            let c = pal.hue(self.hue + 0.1 * lvl + (i % 5) as f32 * 0.03);
            stage::beam(out, start, end, 0.07, c, gain * (0.3 + 1.2 * lvl), style);
        }
        stage::env(out, rx, pal, 1, 0.05);
    }
}
