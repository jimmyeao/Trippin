//! Two independent scratch routines, with the handover also steering
//! the camera, towers, spotlights and halo rings.
use super::decks::Decks;
use super::djbot::Station;
use super::mesh::MeshData;
use super::robot::{self, Kit, RobotMats::Glow};
use super::rx::{Rx, follow};
use super::show::{Frame, Geometry, Pal, Show};
use super::stage::param;
use super::xf::Xf;
use crate::showparams::ParamDef;

#[derive(Default)]
pub struct Battle {
    kit: Kit,
    stations: [Station; 2],
    decks: [Decks; 2],
    active: Option<f32>,
    knobs: Option<[f32; 7]>,
}
impl Show for Battle {
    fn shader(&self) -> &'static str {
        "robot.wgsl"
    }
    fn geometry(&self) -> Geometry {
        Geometry::Instanced
    }
    fn params(&self) -> Vec<ParamDef> {
        vec![
            param("hueBase", "Colour", 0., 1., 0.5),
            param("swapBars", "Swap bars", 1., 16., 4.),
            param("lasers", "Lasers", 0., 3., 1.),
            param("laserSpread", "Laser spread", 0.3, 2., 1.),
            param("spots", "Spotlights", 0., 3., 1.),
            param("wall", "LED wall", 0., 2., 1.),
            param("sway", "Camera sway", 0., 2., 1.),
        ]
    }
    fn set_params(&mut self, v: &[f32]) {
        self.knobs = v.try_into().ok();
    }
    fn build(&mut self) -> Vec<MeshData> {
        let mut m = robot::meshes();
        // Copy mesh handles, keeping independent meter and filter envelopes
        // so rendering the second station doesn't advance the first twice.
        self.decks[0].build_station(&mut m);
        self.decks[1] = self.decks[0].clone();
        m
    }
    fn cut_in(&mut self) {
        self.kit = Kit::default();
        self.stations = Default::default();
        for decks in &mut self.decks {
            decks.reset_station();
        }
        self.active = None;
    }
    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        let [base, bars, lasers, spread, spots, wall, sway] = self.knobs.unwrap_or([0.5, 4., 1., 1., 1., 1., 1.]);
        let dt = dt.clamp(0.0001, 0.05);
        let mut r = self.kit.frame(rx, pal, out, base, 0.08);
        let target = (r.b / (4. * bars.round().max(1.))).floor().rem_euclid(2.);
        let act = follow(self.active.unwrap_or(target), target, 2., 2., dt);
        self.active = Some(act);
        let both = (rx.impact * 2.2).min(1.);
        let activity = [(1. - act).max(both), act.max(both)];
        let sw = (r.phrase * 0.5).sin() * sway;
        r.camera(
            [sw * 5. + (act - 0.5) * 7., 7. + 0.6 * r.phrase.sin(), -23. + 4. * rx.tension],
            [(act - 0.5) * 5., 8., 5.],
            50.,
        );
        for (d, x) in [-9., 9.].into_iter().enumerate() {
            let hue = r.hue + 0.18 * d as f32;
            self.stations[d].draw(&mut r, &mut self.decks[d], Xf::t([x, 0., 0.]), hue, activity[d], dt);
            for j in 0..10 {
                let i = j as f32;
                let level = rx.spec_at(if d == 0 { i * 0.1 } else { (9. - i) * 0.1 });
                let on = (level * 10. - (9. - i) + 0.35).clamp(0., 1.) * (0.35 + 0.65 * activity[d]);
                r.block([x, 13. + i * 0.9, 7.5], [3.2 - 0.12 * i, 0.5, 0.3], Glow(hue + 0.03 * i, 0.05 + 2.4 * on));
            }
        }
        r.out.mirror_floor(0., 105., 0.35);
        for (d, x) in [-9., 9.].into_iter().enumerate() {
            let hue = r.hue + 0.18 * d as f32;
            Station::halo(&mut r, Xf::t([x, 0., 0.]), hue, activity[d]);
            r.shaft([x, 30., 6.], [x, 8., 4.9], hue, spots * (0.03 + 0.3 * activity[d]), 0.014);
        }
        r.screen([0., 12., 16.], [60., 24.], [100., 40.], false, r.hue + 0.1, r.gain * 0.9 * wall);
        r.fan(robot::Fan::Battle, spread, lasers * (0.3 + 0.7 * rx.mid_fast + 0.4 * rx.impact));
        r.air();
    }
}
