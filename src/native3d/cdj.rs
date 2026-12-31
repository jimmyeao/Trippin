//! The physical jog stays still during playback. Only its LCD playhead rotates.
use super::booth::{Booth, Mix, Mixer, mixer_shot};
use super::gear_mesh::*;
use super::lit::smooth01;
use super::maps::Map;
use super::mesh::{self, MeshData, V3};
use super::rx::{Rx, follow};
use super::show::{Frame, Geometry, Pal, Screen, Show};
use super::xf::{Xf, euler};
use crate::showparams::ParamDef;

#[derive(Default)]
struct Parts {
    body: Part,
    foot: Part,
    slot: Part,
    pod: Part,
    screen_q: Part,
    jog_top: Part,
    jog_ring: Part,
    jog_disp: Part,
    jog_glow: Part,
    big_btn: Part,
    big_ring: Part,
    small_btn: Part,
    pad: Part,
    round_btn: Part,
    tempo_cap: Part,
    tempo_line: Part,
    knob_s: Part,
    browse: Part,
    browse_ring: Part,
    lever: Part,
}
impl Parts {
    fn build(m: &mut Vec<MeshData>) -> Self {
        Self {
            body: Part::new(m, mesh::rounded_box([3.20, 1.0, 4.06], 0.04, 3)),
            foot: Part::new(m, lathe(&[[0.0, 0.0], [0.25, 0.0], [0.25, 0.0], [0.25, -0.12], [0.0, -0.12]], 32, false)),
            slot: Part::new(m, mesh::rounded_box([1.6, 0.07, 0.03], 0.012, 2)),
            pod: Part::new(m, mesh::rounded_box([2.2, 0.30, 1.10], 0.05, 3)),
            screen_q: Part::new(m, mesh::quad_up(1.56, 0.88)),
            jog_top: Part::new(
                m,
                lathe(&[[0.0, 0.19], [0.78, 0.19], [0.80, 0.18], [0.80, 0.18], [0.80, 0.10]], 96, false),
            ),
            jog_ring: Part::new(
                m,
                lathe(&[[0.81, 0.16], [0.95, 0.15], [1.01, 0.12], [1.03, 0.08], [1.03, 0.08], [1.03, 0.0]], 120, false),
            ),
            jog_disp: Part::new(m, lathe(&[[0.0, 0.195], [0.36, 0.195], [0.36, 0.195], [0.36, 0.19]], 64, false)),
            jog_glow: Part::new(m, lathe(&[[0.802, 0.175], [0.81, 0.165]], 96, false)),
            big_btn: Part::new(
                m,
                lathe(&[[0.0, 0.08], [0.15, 0.075], [0.17, 0.06], [0.17, 0.06], [0.17, 0.0]], 48, false),
            ),
            big_ring: Part::new(m, lathe(&[[0.175, 0.045], [0.205, 0.04], [0.205, 0.04], [0.205, 0.0]], 48, false)),
            small_btn: Part::new(m, mesh::rounded_box([0.16, 0.045, 0.085], 0.018, 2)),
            pad: Part::new(m, mesh::rounded_box([0.21, 0.06, 0.12], 0.025, 2)),
            round_btn: Part::new(
                m,
                lathe(&[[0.0, 0.05], [0.08, 0.045], [0.085, 0.035], [0.085, 0.035], [0.085, 0.0]], 32, false),
            ),
            tempo_cap: Part::new(m, mesh::rounded_box([0.24, 0.14, 0.20], 0.03, 3)),
            tempo_line: Part::new(m, mesh::rounded_box([0.21, 0.004, 0.016], 0.001, 1)),
            knob_s: Part::new(m, knob(0.065, 0.13)),
            browse: Part::new(m, knob(0.13, 0.20)),
            browse_ring: Part::new(m, lathe(&[[0.135, 0.05], [0.155, 0.045], [0.155, 0.045], [0.155, 0.0]], 48, false)),
            lever: Part::new(m, mesh::rounded_box([0.10, 0.12, 0.22], 0.03, 2)),
        }
    }
}
const PADS: [V3; 8] = [
    [0.1, 1., 0.2],
    [0.1, 1., 0.2],
    [1., 0.5, 0.05],
    [0.1, 0.4, 1.],
    [1., 0.1, 0.4],
    [0.1, 1., 0.2],
    [0.6, 0.1, 1.],
    [1., 0.85, 0.1],
];
fn cj(i: usize, x: f32, z: f32, y: f32) -> V3 {
    panel([if i == 0 { -3.315 } else { 3.315 }, 1.10, -0.04], x - 160., z - 203., y)
}
#[derive(Default)]
struct Player {
    pos: f32,
    jog: f32,
    pitch: f32,
    playing: bool,
    cued: bool,
    looping: bool,
    play_press: f32,
    cue_press: f32,
    pad: usize,
    fire: f32,
}
impl Parts {
    fn player(&self, out: &mut Frame, i: usize, p: &Player, master: bool, booth: &Booth, rx: &Rx) {
        let at = |x, z, y| cj(i, x, z, y);
        let leds = booth.leds;
        let glow = booth.extra;
        let blue = [0.3, 0.8, 3.];
        let amber = [3., 1.3, 0.1];
        self.body.print(out, Xf::t(at(160., 203., -50.)), Finish([0.02, 0.02, 0.022], 0.2, 0.3, 0.), 1.);
        for x in [40., 280.] {
            for z in [40., 366.] {
                self.foot.at(out, at(x, z, -100.), RUBBER);
            }
        }
        self.slot.at(out, at(160., -1., -55.), GLOSS);
        // The screen and soft keys share the pod's tilt. A small clearance
        // above its surface keeps the display out of the depth pre-pass tie.
        let pod = Xf::tr(at(170., 352., 12.), euler(-14., 0., 0.));
        self.pod.draw(out, pod, GLOSS);
        self.screen_q.mode(
            out,
            pod.then(&Xf::t([0., 0.152, -0.08])),
            [7., 1.15 * glow, i as f32, p.pos],
            [p.looping as u8 as f32, p.playing as u8 as f32, 0., 0.],
        );
        for j in 0..4 {
            self.small_btn.draw(out, pod.then(&Xf::t([-0.72 + j as f32 * 0.48, 0.152, 0.45])), CAP);
            self.small_btn.at(out, at(33., 392. - 22. * j as f32, 1.), CAP);
        }
        self.browse_ring.at(out, at(300., 372., 0.), ALU);
        self.browse.knurl(out, Xf::tr(at(300., 372., 0.), euler(0., 30. + i as f32 * 70., 0.)), BLACK, 0.13);
        for z in [341.5, 319.5] {
            self.small_btn.at(out, at(300., z, 1.), CAP);
        }
        for (k, col) in PADS.into_iter().enumerate() {
            let fire = if p.pad == k { p.fire } else { 0. };
            self.pad.button(
                out,
                Xf::t(at(78. + 26. * k as f32, 283.5, 1.)),
                mesh::mul(col, 0.06),
                0.6,
                col,
                (0.35 + 3.5 * fire) * leds,
            );
        }
        let blink = rx.beat_s.rem_euclid(1.) < 0.5;
        for x in [24., 48.] {
            self.round_btn.button(
                out,
                Xf::t(at(x, 262., 0.)),
                [0.2, 0.1, 0.02],
                0.3,
                amber,
                if p.looping && blink { leds } else { 0.08 * leds },
            );
        }
        self.small_btn.led(out, Xf::t(at(36., 236., 1.)), amber, leds * if p.looping { 0.8 } else { 0.05 });
        for z in [128., 158.] {
            for x in [22., 47.] {
                self.small_btn.at(out, at(x, z, 1.), CAP);
            }
        }
        self.lever.draw(out, Xf::tr(at(34., 201., 4.), euler(-20., 0., 0.)), CAP);
        let play = if p.playing {
            1.
        } else if blink {
            0.8
        } else {
            0.08
        };
        let cue = if p.cued {
            1.
        } else if p.playing {
            0.1
        } else {
            0.25
        };
        for (z, colour, level, press) in
            [(40., [0.2, 3.2, 0.9], play, p.play_press), (95., [3.2, 1.2, 0.1], cue, p.cue_press)]
        {
            self.big_ring.led(out, Xf::t(at(35., z, 0.)), colour, level * leds);
            // The contact closes at the event. Give the cap a short
            // downstroke and a longer spring return over the next 180 ms.
            let depth = smooth01((1. - press) * 5.) * smooth01(press * 1.25);
            self.big_btn.at(out, at(35., z, -2. * depth), CHROME);
        }
        let jog = at(165., 160., 0.);
        self.jog_ring.mode(out, Xf::t(jog), [8., 0., 0.2, 0.], [0.02, 0.02, 0.022, 0.]);
        // The brushed jog surface catches the same moving lights as the vinyl.
        self.jog_top.mode(out, Xf::t(jog), [10., 1., 0.28, 0.], [0.09, 0.09, 0.10, 0.75]);
        self.jog_glow.led(out, Xf::t(jog), [0.25, 0.6, 3.], (0.7 + 0.5 * rx.bass_fast) * leds);
        self.jog_disp.mode(out, Xf::t(jog), [6., glow, p.jog, p.pos], [0.; 4]);
        let tz = 106. - 680. * p.pitch;
        self.tempo_cap.at(out, at(297.5, tz, 6.), CAP);
        self.tempo_line.at(out, at(297.5, tz, 13.1), LINE);
        self.small_btn.at(out, at(297.5, 210., 1.), CAP);
        for (x, z, c, k) in [
            (297.5, 192., [3., 0.4, 0.1], 0.9),
            (282., 235., blue, if p.playing { 1. } else { 0.1 }),
            (305., 235., [3., 1.4, 0.1], if master { 1. } else { 0.08 }),
            (285., 261., blue, 0.9),
        ] {
            self.small_btn.led(out, Xf::t(at(x, z, 1.)), c, k * leds);
        }
        self.knob_s.knurl(out, Xf::tr(at(306., 284., 0.), euler(0., -40., 0.)), BLACK, 0.065);
    }
}
#[derive(Default)]
pub struct Cdj {
    parts: Parts,
    booth: Booth,
    mixer: Mixer,
    players: [Player; 2],
    prev: Option<f32>,
    loop_shot: Option<bool>,
    calm: bool,
}
impl Show for Cdj {
    fn shader(&self) -> &'static str {
        "booth.wgsl"
    }
    fn geometry(&self) -> Geometry {
        Geometry::Instanced
    }
    fn screens(&self) -> &'static [Screen] {
        &[Screen::Sky]
    }
    fn images(&self) -> &'static [Map] {
        &[Map::CdjPlate, Map::MixPanel, Map::FxScreen, Map::CdjScreen0, Map::CdjScreen1]
    }
    fn mesh_map_slots(&self) -> usize {
        9
    }
    fn params(&self) -> Vec<ParamDef> {
        Booth::params(Some(super::stage::param("glow", "Screen glow", 0.3, 2., 1.)))
    }
    fn set_params(&mut self, v: &[f32]) {
        self.booth.set(v);
    }
    fn build(&mut self) -> Vec<MeshData> {
        let mut m = Vec::new();
        self.booth.build(&mut m);
        self.mixer.build(&mut m);
        self.parts = Parts::build(&mut m);
        m
    }
    fn cut_in(&mut self) {
        self.prev = None;
        self.loop_shot = None;
        self.calm = false;
        self.players = Default::default();
    }
    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        let dt = dt.clamp(0.0001, 0.05);
        self.booth.frame(rx, pal, out);
        // A band per half-beat in the scrolling sixteen-beat LCD window.
        for (slot, bins) in out.g[2..10].iter_mut().zip(rx.spec.chunks_exact(4)) {
            slot.copy_from_slice(bins);
        }
        let leds = self.booth.leds;
        let drift = self.booth.drift;
        let mc = Mix::at(rx);
        self.mixer.draw(out, rx, mc, dt, leds);
        let prev = self.prev.replace(rx.beat_s);
        let delta = prev.map_or(0., |b| (rx.beat_s - b).rem_euclid(4096.));
        let calm = rx.calm > 0.5;
        for (i, p) in self.players.iter_mut().enumerate() {
            let master = i == mc.playing;
            let playing = master || mc.bar >= 24.;
            let cued = !master && (20.0..24.0).contains(&mc.bar);
            let pitch = (rx.bpm.clamp(60., 200.) / [124., 126.][i] - 1.).clamp(-0.10, 0.10);
            // A cut can land anywhere in the mix. Put both displays at that
            // point without synthesising a PLAY or CUE press on the cut.
            if prev.is_none() {
                p.pos = if master {
                    32. + 4. * mc.bar
                } else if mc.bar < 10. {
                    160.
                } else {
                    (mc.bar - 24.).max(0.) * 4.
                };
                p.pitch = pitch;
            }
            if !master && (10.0..24.0).contains(&mc.bar) {
                p.pos = 0.;
                p.jog = 0.;
            }
            let was_playing = p.playing;
            p.play_press =
                if prev.is_some() && playing != was_playing { 1. } else { (p.play_press - dt / 0.18).max(0.) };
            p.cue_press = if prev.is_some() && cued && !p.cued { 1. } else { (p.cue_press - dt / 0.18).max(0.) };
            p.playing = playing;
            p.cued = cued;
            p.pitch = follow(p.pitch, pitch, 12., 12., dt);
            p.fire = (p.fire - dt / 0.6).max(0.);
            if !master {
                p.looping = false;
            } else {
                if calm && !self.calm {
                    p.looping = true;
                }
                if rx.dropped {
                    p.looping = false;
                    p.fire = 1.;
                    p.pad = (mc.cycle * 3 + mc.bar.floor() as i32).rem_euclid(8) as usize;
                }
            }
            if playing {
                let start = (p.pos / 4.).floor() * 4.;
                if delta < 2. {
                    // Only count the fraction of a frame after PLAY. This
                    // keeps the two beat grids aligned across the handoff.
                    p.pos += if was_playing { delta } else { delta.min(4. * (mc.bar - 24.).max(0.)) };
                }
                if p.looping && p.pos >= start + 4. {
                    p.pos -= 4.;
                }
                p.jog = (p.jog + dt * (100. / 180.) * (1. + p.pitch)).fract();
            }
            self.parts.player(out, i, p, master, &self.booth, rx);
        }
        self.calm = calm;
        let (shot, i, u, sw) = self.booth.shot(mc, true);
        // Pick the subject on the cut. Releasing a loop in the middle of
        // this shot mustn't teleport the camera from the pads to the LCD.
        let pads = if shot == 2 {
            *self.loop_shot.get_or_insert(self.players[i].looping)
        } else {
            self.loop_shot = None;
            false
        };
        let at = |x, z, y| cj(i, x, z, y);
        let (look, offset) = match shot {
            1 | 7 => (at(165., 185., 20.), [-1.1 - 0.3 * sw, 1.1, -2.]),
            2 if pads => (at(130., 270., 2.), [0.4 * sw - 0.3, 1.3, -1.5]),
            2 => (at(170., 345., 30.), [0.19 * sw, 1.23, -0.89]),
            // The incoming player is still cued at zero here. Stay on
            // the running waveform until we cut to the pitch slider.
            4 => (cj(mc.playing, 170., 345., 30.), [-0.17 * sw, 1.17, -0.92]),
            3 | 8 => mixer_shot(shot == 8, sw),
            5 => (at(290., 150., 0.), [-0.6 - 0.2 * sw, 1.2, -1.6]),
            6 => (at(45., 70., 0.), [0.5 + 0.2 * sw, 1., -1.3]),
            _ => ([0., 1.1, -0.27], [0.38 * sw, 5.94, -4.64 + 0.23 * u * drift]),
        };
        self.booth.camera(out, look, offset, 1.92);
    }
}
