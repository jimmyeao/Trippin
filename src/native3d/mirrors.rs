//! MirrorWallShow. One pivot per panel, with the brightest of two spots reflected into the air.

use std::f32::consts::TAU;

use super::gear::{self, Cycle, Material, Rings};
use super::mesh::{self, MeshData, V3, add, dot, lerp3, mul, norm, sub};
use super::rx::{ClkAcc, Rx};
use super::show::{Frame, Geometry, Pal, Show};
use super::stage::{self, BeamStyle, BeatClock, Shots, param};
use super::xf::{Xf, euler, from_to, m3_apply};
use crate::showparams::ParamDef;

pub struct Mirrors {
    shots: Shots,
    beats: BeatClock,
    travel: ClkAcc,
    cycle: Cycle,
    rings: Rings,
    from: [V3; 144],
    pose: [V3; 144],
    tilt_amt: f32,
    beams: f32,
    glints: f32,
    haze_amt: f32,
    drift: f32,
    zoom: f32,
}

impl Default for Mirrors {
    fn default() -> Self {
        Self {
            shots: Default::default(),
            beats: Default::default(),
            travel: Default::default(),
            cycle: Default::default(),
            rings: Default::default(),
            from: [[0.0; 3]; 144],
            pose: [[0.0; 3]; 144],
            tilt_amt: 1.0,
            beams: 1.0,
            glints: 1.0,
            haze_amt: 1.0,
            drift: 1.0,
            zoom: 1.0,
        }
    }
}

impl Show for Mirrors {
    fn shader(&self) -> &'static str {
        "gear.wgsl"
    }

    fn geometry(&self) -> Geometry {
        Geometry::Instanced
    }

    fn params(&self) -> Vec<ParamDef> {
        vec![
            param("tiltamt", "Tilt", 0.2, 2.0, 1.0),
            param("beams", "Beams", 0.0, 2.0, 1.0),
            param("glints", "Glints", 0.0, 2.0, 1.0),
            param("hazeamt", "Haze", 0.0, 2.0, 1.0),
            param("drift", "Drift", 0.0, 2.0, 1.0),
            param("zoom", "Camera distance", 0.5, 2.0, 1.0),
        ]
    }

    fn set_params(&mut self, v: &[f32]) {
        if let [tilt_amt, beams, glints, haze_amt, drift, zoom] = *v {
            self.tilt_amt = tilt_amt;
            self.beams = beams;
            self.glints = glints;
            self.haze_amt = haze_amt;
            self.drift = drift;
            self.zoom = zoom;
        }
    }

    fn build(&mut self) -> Vec<MeshData> {
        vec![
            mesh::rounded_box([0.5, 0.5, 0.012], 0.005, 1),
            mesh::rounded_box([0.12, 0.12, 0.36], 0.01, 1),
            mesh::rounded_box([9.46, 5.54, 0.12], 0.04, 2),
            gear::lathe(&[[0.0, 0.22], [0.14, 0.22], [0.16, 0.2], [0.12, -0.25], [0.0, -0.25]], 20),
            mesh::plane(120.0, 36.0),
        ]
    }

    fn cut_in(&mut self) {
        self.shots = Shots::default();
        self.beats = BeatClock::default();
        self.cycle = Cycle::default();
        self.rings = Rings::default();
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        let b = self.beats.step(rx.beat_s);
        let c = self.travel.step(rx.clk, 1.0);
        // Stay behind both projectors even on the oblique close-ups.
        // The glints and the shaft fades must use this frame's eye.
        out.cam = self.shots.camera(b, dt, self.zoom, self.drift, |shot, sw| match shot {
            0 => ([2.0 * sw, 2.6, -12.0], [0.0, 3.4, 4.0], 0.96),
            1 => ([-7.0, 3.4, -14.0 + sw], [1.0, 3.4, 4.0], 0.96),
            2 => ([6.0 + sw, 1.5, -12.0], [-0.5, 4.0, 4.0], 0.96),
            _ => ([1.5 + sw, 5.6, -12.0], [1.2, 3.0, 4.0], 0.96),
        });
        out.cam.fov = 29.0;
        self.rings.step(rx, dt, 7.0, 10.0);
        let (form, changed, mix) = self.cycle.step(b, &[0, 1, 2, 0, 3, 1, 2, 3]);
        if changed {
            self.from = self.pose;
        }
        let amp = self.tilt_amt * (0.6 + 0.6 * rx.bass_fast) * (1.0 - 0.6 * rx.calm);
        let gain = rx.gain(0.85, 1.2);
        let hues = [pal.hue(b / 512.0), pal.hue(b / 512.0 + 0.45)];
        let colours = hues.map(|v| lerp3([1.0; 3], v, 0.8));
        let src = [[-6.0, 6.5, -5.0], [6.0, 6.5, -5.0]];
        let mut aim = [[0.0; 3]; 2];
        // The moving footprints below light the glass. Keep only a
        // little spill on the hardware and a dark room in the facets.
        gear::lights(
            out,
            [
                ([0.0, 5.0, -8.0, 14.0], [0.008, 0.009, 0.012]),
                ([-6.0, 6.5, -5.0, 14.0], mul(colours[0], 0.025 * gain)),
                ([6.0, 6.5, -5.0, 14.0], mul(colours[1], 0.025 * gain)),
                ([0.0, 1.0, 2.0, 6.0], [0.002, 0.003, 0.004]),
            ],
            [0.012, 0.014, 0.018],
            mul(hues[0], 0.024),
            mul(hues[1], 0.024),
            0.5,
        );
        // Open the iris with the fan. The footprint grows across tile
        // boundaries while the peak stays at the same intensity.
        let footprint = 1.0 + 1.35 * rx.kick;
        let spot = BeamStyle { spread: 0.03 * footprint.sqrt(), core: 20.0, smoke: 0.7, fade: 0.98, hot: 0.3 };
        let bounce = BeamStyle { spread: 0.006, core: 40.0, smoke: 0.85, fade: 0.7, hot: 0.45 };
        let dark = [0.0; 3];
        for k in 0..2 {
            let dir = if k == 0 { 1.0 } else { -1.0 };
            let x = dir * 3.8 * (b * TAU / 8.0 + k as f32 * 1.2).sin();
            // The two pools sweep opposite ways by about two rows
            // on the kick. The fixtures and their rays share the aim.
            let y = 3.4 + 1.1 * (b * TAU / 16.0 + k as f32).sin() + dir * 1.2 * rx.kick;
            aim[k] = [x, y, 4.0];
            let d = norm(sub(aim[k], src[k]));
            let xf = Xf::tr(src[k], from_to([0.0, 1.0, 0.0], d));
            Material([0.03, 0.03, 0.033], 0.2, 0.45).draw(out, 3, xf, dark);
            stage::beam(out, add(src[k], mul(d, 0.22)), aim[k], 0.07, colours[k], 0.12 * gain * self.beams, spot);
        }
        // Set the fixed backboard behind the furthest tilted corner.
        Material([0.05, 0.05, 0.055], 0.9, 0.35).draw(out, 2, Xf::t([0.0, 3.4, 4.45]), dark);
        for i in 0..144 {
            let (ix, iy) = (i % 16, i / 16);
            let (x, y) = (ix as f32 / 7.5 - 1.0, iy as f32 / 4.0 - 1.0);
            let p = [x * 4.2, 3.4 + y * 2.24, 4.0];
            let want = match form {
                0 => [(rx.spec_at(x.abs() * 0.95 + 0.02) - 0.35) * 50.0 * (1.0 - 0.4 * y.abs()), x * 8.0, 0.0],
                1 => [6.0 * (y * 2.0 + c * 0.6).sin(), 26.0 * (x * 5.0 - c * 1.5).sin(), 0.0],
                2 => {
                    let r = (x * x + y * y * 0.4).sqrt();
                    let w = (r * 8.0 - c * 1.4).cos() * 24.0;
                    mul(norm([-y, x, 0.0]), w)
                }
                _ => {
                    let sign = if (ix + iy) % 2 == 0 { 1.0 } else { -1.0 };
                    mul([16.0, 22.0, 0.0], sign * (b * TAU / 4.0).sin())
                }
            };
            self.pose[i] = lerp3(self.from[i], want, mix);
            let ring = self.rings.at(p[0].hypot(p[1] - 3.4), 4.0, 3.0, 1.2);
            let fan = 16.0 * self.tilt_amt * rx.kick;
            let rot = euler(self.pose[i][0] * amp + ring - y * fan, self.pose[i][1] * amp + x * fan, 0.0);
            let n = m3_apply(&rot, [0.0, 0.0, -1.0]);
            let eye = norm(sub(out.cam.pos, p));
            let mut glint = dark;
            let mut pools = [0.0; 2];
            let mut rays = [dark; 2];
            for k in 0..2 {
                let offset = sub(p, aim[k]);
                let pool = (-dot(offset, offset) / footprint).exp();
                let incident = norm(sub(p, src[k]));
                let refl = sub(incident, mul(n, 2.0 * dot(n, incident)));
                // Only the centre catches the spot directly. Outside
                // that patch the facet has to turn into the reflection.
                let highlight = 0.34 * pool.powi(4) + pool * dot(refl, eye).max(0.0).powi(48);
                glint = add(glint, mul(colours[k], highlight));
                pools[k] = pool;
                rays[k] = refl;
            }
            // Blend at the overlap. Picking the brighter spot outright
            // would flip a whole row of reflected rays in one frame.
            let best = pools[0].max(pools[1]);
            let mix = super::lit::smooth01(0.5 + (pools[1] - pools[0]) / best.max(0.001));
            let ray = norm(lerp3(rays[0], rays[1], mix));
            let tint = lerp3(colours[0], colours[1], mix);
            let front = super::lit::smooth01((0.2 - ray[2]) / 0.25);
            let power = best * best * 0.14 * gain * self.beams * (1.0 - 0.55 * rx.calm) * front;
            stage::beam(out, add(p, mul(ray, 0.03)), add(p, mul(ray, 8.0)), 0.012, tint, power, bounce);
            let emit = mul(glint, 3.0 * self.glints * (1.0 + 0.6 * rx.impact));
            Material([0.95, 0.95, 0.97], 1.0, 0.05).draw(out, 0, Xf::tr(p, rot), emit);
            Material([0.03, 0.03, 0.032], 0.2, 0.5).draw(out, 1, Xf::t(add(p, [0.0, 0.0, 0.21])), dark);
        }
        gear::finish(out, rx, pal, 4, 0.025 * self.haze_amt);
    }
}
