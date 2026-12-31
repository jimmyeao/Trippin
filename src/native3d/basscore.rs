//! basscore_3d: a floating sub-bass plate with kicks running out to its
//! rim. The membrane is the subject. The 24 shafts round it stay dim and
//! move in height, leaving the rings readable (BasscoreShow.cs).

use std::f32::consts::TAU;

use super::lit::smooth01;
use super::mesh::{self, MeshData};
use super::rx::{ClkAcc, Rx};
use super::show::{CamRig, Draw, Frame, Pal, Show};
use super::stage::{self, BeamStyle, param};
use crate::showparams::ParamDef;

const RADIUS: f32 = 16.0;
const PLATE_Y: f32 = 2.6;
const SHAFT_R: f32 = RADIUS + 2.5;
const SHAFTS: usize = 24;

#[derive(Clone, Copy)]
struct Ring {
    r: f32,
    age: f32, // negative while waiting for a staggered drop
    strength: f32,
}

pub struct Basscore {
    rig: CamRig,
    travel: ClkAcc,
    rings: [Option<Ring>; 4],
    since_kick: f32,
    hue: f32,
    ripple: f32,
    kick_rings: f32,
    ring_speed: f32,
    shaft_h: f32,
    shafts: f32,
    haze: f32,
    zoom: f32,
    formation: f32,
}

impl Default for Basscore {
    fn default() -> Self {
        Self {
            rig: CamRig::default(),
            travel: ClkAcc::default(),
            rings: [None; 4],
            since_kick: 1.0,
            hue: 0.02,
            ripple: 1.0,
            kick_rings: 1.0,
            ring_speed: 1.0,
            shaft_h: 1.0,
            shafts: 1.0,
            haze: 1.0,
            zoom: 1.0,
            formation: 0.0,
        }
    }
}

impl Basscore {
    fn launch(&mut self, strength: f32, delay: f32) {
        // At low Ring speed all four slots can be busy. Take the most
        // faded one so the next kick always reads, even at a fast tempo.
        let mut slot = 0;
        let mut far = -1.0;
        for (i, ring) in self.rings.iter().enumerate() {
            let Some(ring) = ring else {
                slot = i;
                break;
            };
            if ring.r > far {
                far = ring.r;
                slot = i;
            }
        }
        self.rings[slot] = Some(Ring { r: 0.02, age: -delay, strength });
    }

    fn pulses(&mut self, rx: &Rx, dt: f32, out: &mut Frame) {
        self.since_kick += dt;
        // One attack per kick. Shorten Unity's 350 ms guard at high
        // tempos so a fast four-on-the-floor doesn't lose alternate beats.
        let gap = (42.0 / rx.bpm.max(1.0)).min(0.35);
        if rx.kick_onset && rx.drums && self.since_kick >= gap {
            self.since_kick = 0.0;
            self.launch(0.8 + 0.5 * rx.bass_slow.clamp(0.0, 1.0), 0.0);
        }
        if rx.dropped {
            self.launch(2.2, 0.0);
            self.launch(2.0, 0.15);
            self.launch(1.8, 0.3);
        }

        let speed = (0.9 + 0.4 * rx.intensity.clamp(0.0, 1.0)) * self.ring_speed;
        out.g[1] = [-1.0; 4];
        out.g[2] = [0.0; 4];
        for (i, slot) in self.rings.iter_mut().enumerate() {
            let Some(ring) = slot else { continue };
            ring.age += dt;
            ring.r += speed * ring.age.clamp(0.0, dt);
            if ring.r > 1.05 {
                *slot = None;
                continue;
            }
            let env = smooth01(ring.age / 0.065) * (1.0 - ring.r).max(0.0).powf(1.5);
            out.g[1][i] = ring.r;
            out.g[2][i] = 2.55 * ring.strength * env * self.kick_rings;
        }
    }
}

impl Show for Basscore {
    fn shader(&self) -> &'static str {
        "stage.wgsl"
    }

    fn build(&mut self) -> Vec<MeshData> {
        vec![mesh::polar_disc(RADIUS, 192, 72), mesh::plane(110.0, 28.0)]
    }

    fn params(&self) -> Vec<ParamDef> {
        vec![
            param("huebase", "Colour", 0.0, 1.0, 0.02),
            param("ripple", "Ripple depth", 0.2, 2.5, 1.0),
            param("kickrings", "Kick rings", 0.0, 3.0, 1.0),
            param("ringspeed", "Ring speed", 0.3, 2.5, 1.0),
            param("shafth", "Shaft height", 0.3, 2.0, 1.0),
            param("shafts", "Shafts", 0.0, 2.0, 1.0),
            param("hazeamt", "Haze", 0.0, 3.0, 1.0),
            param("zoom", "Camera distance", 0.5, 2.0, 1.0),
            param("formation", "Formation", 0.0, 1.0, 0.0),
        ]
    }

    fn set_params(&mut self, v: &[f32]) {
        if let [hue, ripple, kick_rings, ring_speed, shaft_h, shafts, haze, zoom, ref rest @ ..] = *v {
            self.hue = hue;
            self.ripple = ripple;
            self.kick_rings = kick_rings;
            self.ring_speed = ring_speed;
            self.shaft_h = shaft_h;
            self.shafts = shafts;
            self.haze = haze;
            self.zoom = zoom;
            self.formation = rest.first().copied().unwrap_or_default().clamp(0.0, 1.0);
        }
    }

    fn cut_in(&mut self) {
        self.rig.snap();
        self.rings = [None; 4];
        self.since_kick = 1.0;
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        let (tn, imp) = (rx.tension, rx.impact); // Rx already gives Impact its 0.25 s attack.
        let bass = rx.bass_slow.clamp(0.0, 1.0);
        let phrase = rx.beat_s * (TAU / 64.0);
        // Neither angular rate closes at the energy clock's 4096 wrap.
        let clk = self.travel.step(rx.clk, 1.0);
        self.pulses(rx, dt, out);
        let level = (0.8 + 0.2 * rx.calm) * (1.0 - 0.35 * tn) * (1.0 + 0.8 * imp);
        let amp = (0.5 + 1.9 * bass + 1.2 * rx.bass_fast) * (1.0 - 0.4 * tn) * self.ripple;
        let phase = clk * 0.12 + 1.5 * phrase.sin();
        let hue = self.hue + 0.05 * (phrase * 0.5).sin();
        out.g[0] = [amp, phase, hue, 1.35 * level];
        // One travelling ridge opens into a saddle, then three rotating
        // lobes. Leave the radius and timing of every kick independent.
        let [_, ridge, saddle, petals] = stage::formation(rx.beat_s);
        let angle = 0.085 * clk + 0.7 * phrase.sin();
        let depth = self.formation * (0.7 + 0.6 * rx.mid_slow.clamp(0.0, 1.0));
        out.g[12] = [angle, depth * ridge, depth * saddle, depth * petals];
        let membrane = [1.0, RADIUS.recip(), 0.0, 0.0];
        out.draws.push(Draw { add: true, ..Draw::at(0, [0.0, PLATE_Y, 0.0], membrane) });
        out.mirror_floor(0.0, 150.0, 0.3);

        // Use the eased, zoomed eye for the shaft fade, including on cut-in.
        let b = rx.cam_beat;
        let swing = (b * (TAU / 128.0)).sin();
        let r = 34.0 - 6.0 * tn + (b * (TAU / 64.0)).sin() * 3.0;
        let y = 21.0 + (b * (TAU / 48.0)).sin() * 1.2;
        let y = y + self.formation * (11.0 * ridge - 9.0 * saddle + 7.0 * petals);
        let want = [swing.sin() * r, y, -swing.cos() * r];
        let portrait = smooth01((1.0 - out.aspect) / 0.4375);
        let zoom = self.zoom + portrait * self.formation * (0.2 + 0.3 * petals);
        out.cam = stage::orbit(&mut self.rig, rx, dt, want, 3.5, zoom, SHAFT_R + 5.5);

        let style = BeamStyle { spread: 0.008, core: 14.0, smoke: 0.6, fade: 0.45, hot: 0.2 };
        let intensity = 0.3 * level * (0.6 + 0.6 * rx.intensity) * self.shafts;
        // Short enough to see the tips even when the kick and drop coincide.
        let rise = 4.0 * bass + 2.0 * rx.kick + 1.5 * tn + 2.0 * imp;
        for i in 0..SHAFTS {
            let t = i as f32 / SHAFTS as f32;
            let a = t * TAU;
            let wave = 0.6 + 0.4 * (a * 3.0 - clk * 0.1).sin();
            let h = (2.0 + rise * wave) * self.shaft_h;
            let foot = [a.cos() * SHAFT_R, PLATE_Y, a.sin() * SHAFT_R];
            let sweep = self.formation * (3.0 + 4.0 * bass)
                * (ridge - saddle + petals * (3.0 * (a - angle)).sin());
            let top = [foot[0] - a.sin() * sweep, PLATE_Y + h, foot[2] + a.cos() * sweep];
            let colour = pal.hue(hue + 0.1 + t * 0.4);
            stage::beam(out, foot, top, 0.14, colour, intensity, style);
        }

        stage::haze(out, rx, pal, 1, [
            ([0.0, 8.0, 12.0], 0.05, 0.08 * self.haze),
            ([0.0, 8.0, -14.0], 0.25, 0.05 * self.haze),
        ]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changing_formation_keeps_the_launched_kick_and_shaft_anchors() {
        let mut show = Basscore { formation: 1.0, ..Basscore::default() };
        let mut rx = Rx::default();
        rx.beat_s = 32.0;
        let mut f = Frame::default();
        let pal = Pal(Vec::new());
        show.launch(1.0, 0.0);
        show.frame(&rx, &pal, 0.1, &mut f);
        let kick = [f.g[1], f.g[2]];
        let foot = f.beams[0].start;
        assert!(f.g[12][2] > 0.0 && kick[1][0] > 0.0);
        assert_ne!(f.beams[0].end[2], foot[2]);
        show.set_params(&[0.02, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0]);
        f.begin();
        show.frame(&rx, &pal, 0.0, &mut f);
        assert_eq!(kick, [f.g[1], f.g[2]]);
        assert_eq!(&f.g[12][1..], &[0.0; 3]);
        assert_eq!(f.beams[0].start, foot);
        assert_eq!(f.beams[0].end[2], foot[2]);
    }

    #[test]
    fn shaft_fade_uses_the_zoomed_eye_on_cut_in() {
        let mut show = Basscore { zoom: 0.5, ..Basscore::default() };
        let mut f = Frame::default();
        let mut rx = Rx::default();
        rx.cam_beat = 0.0; // looking along +Z at the closest allowed radius
        show.frame(&rx, &Pal(Vec::new()), 1.0 / 60.0, &mut f);
        let far = f.beams[6].colour[3];
        let near = f.beams[18].colour[3];
        // The near shaft is 5.5 m away horizontally, despite the high eye.
        assert!(far > 0.0 && near < 0.01 * far);
        assert_eq!(f.beams.len(), SHAFTS);
    }

    #[test]
    fn drops_stagger_and_full_slots_lose_the_furthest_ring() {
        let mut show = Basscore::default();
        let mut f = Frame::default();
        let mut rx = Rx::default();
        rx.cam_beat = 0.0;
        rx.kick_onset = true;
        show.pulses(&rx, 0.05, &mut f);
        assert!(show.rings.iter().all(Option::is_none)); // drums out
        rx.drums = true;
        rx.dropped = true;
        show.frame(&rx, &Pal(Vec::new()), 0.05, &mut f);
        assert_eq!((f.floor.unwrap().draws, f.floor.unwrap().beams, f.beams.len()), (1, 0, 24));
        assert!(f.g[2][0] > 0.0 && f.g[2][1] > 0.0);
        assert_eq!(&f.g[2][2..], &[0.0, 0.0]);
        rx.dropped = false;
        rx.kick_onset = false;
        show.pulses(&rx, 0.15, &mut f);
        assert!(f.g[2][2] > 0.0 && f.g[2][3] == 0.0);
        show.rings[2].as_mut().unwrap().r = 0.9;
        show.launch(1.5, 0.0);
        assert_eq!(show.rings[2].unwrap().strength, 1.5);
        show.cut_in();
        assert!(show.rings.iter().all(Option::is_none));
    }
}
