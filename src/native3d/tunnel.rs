//! Corridor. Fly through fixed ribs and panels. The spectrum opens the light inside each panel.

use super::mesh::MeshData;
use super::rx::ClkAcc;
use super::rx::Rx;
use super::scenery::Flight;
use super::show::{Frame, Pal, Screen, Show};
use super::stage::param;
use crate::showparams::ParamDef;
use std::f32::consts::TAU;

pub struct Tunnel {
    travel: Flight,
    phase: ClkAcc,
    width: f32,
    flight: f32,
    bend: f32,
    ribs: f32,
    roll: f32,
    hue: f32,
}
impl Default for Tunnel {
    fn default() -> Self {
        Self {
            travel: Default::default(),
            phase: Default::default(),
            width: 1.0,
            flight: 1.0,
            bend: 1.0,
            ribs: 1.0,
            roll: 1.0,
            hue: 0.5,
        }
    }
}
impl Show for Tunnel {
    fn shader(&self) -> &'static str {
        "tunnel.wgsl"
    }
    fn geometry(&self) -> super::show::Geometry {
        super::show::Geometry::Screen
    }
    fn screens(&self) -> &'static [Screen] {
        &[Screen::Sky]
    }

    fn params(&self) -> Vec<ParamDef> {
        vec![
            param("width", "Width", 0.5, 2.0, 1.0),
            param("flight", "Flight speed", 0.3, 3.0, 1.0),
            param("bend", "Bend", 0.0, 3.0, 1.0),
            param("ribs", "Rib depth", 0.0, 3.0, 1.0),
            param("roll", "Roll", 0.0, 3.0, 1.0),
            param("hue", "Colour", 0.0, 1.0, 0.5),
        ]
    }
    fn set_params(&mut self, v: &[f32]) {
        if let [width, flight, bend, ribs, roll, hue] = *v {
            self.width = width;
            self.flight = flight;
            self.bend = bend;
            self.ribs = ribs;
            self.roll = roll;
            self.hue = hue;
        }
    }
    fn build(&mut self) -> Vec<MeshData> {
        Vec::new()
    }

    fn cut_in(&mut self) {
        self.travel = Flight::default();
    }
    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        super::scenery::globals(rx, pal, out);
        let phrase = rx.beat_s * TAU / 64.0;
        let (s, c) = (6.0 * self.roll * phrase.sin()).to_radians().sin_cos();
        out.cam = super::scenery::camera([0.0; 3], [0.0, 0.0, 1.0], 1.0, 62.0);
        out.up = [-s, c, 0.0];
        // 4 m panel pitch. Only the track coordinate moves, so bends
        // don't wobble and the wall never pumps with the drums.
        let z = self.travel.step(rx, dt, 7.0 * self.flight, 4.0);
        let t = self.phase.step(rx.clk, 1.0);
        out.g[0] = [9.0 * self.width, z, 3.5 * self.bend, self.ribs];
        out.g[1] = [t * 0.4, self.hue + 0.1 * (phrase * 0.5).sin(), 0.9 + rx.energy, 1.0 - 0.5 * rx.tension];
    }
}
