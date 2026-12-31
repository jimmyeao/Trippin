//! GearRig's shared table, club and DJM layout. Channel strips 2 and 3
//! trade places on the downbeat after the eight-bar crossfade.
use super::gear_mesh::*;
use super::lit::smooth01;
use super::mesh::{self, MeshData, V3, add, mul};
use super::rx::{Rx, follow};
use super::show::{Cam, Frame, Pal};
use super::stage::param;
use super::xf::{Xf, euler};
use crate::showparams::ParamDef;
use std::f32::consts::{PI, TAU};

#[derive(Clone, Default)]
struct Parts {
    body: Part,
    knob_s: Part,
    knob: Part,
    knob_l: Part,
    cue_btn: Part,
    fader_cap: Part,
    xf_cap: Part,
    fader_line: Part,
    meter_q: Part,
    screen_q: Part,
    fx_btn: Part,
    on_off: Part,
    toggle: Part,
}
impl Parts {
    fn build(m: &mut Vec<MeshData>) -> Self {
        Self {
            body: Part::new(m, mesh::rounded_box([3.33, 1.0, 4.14], 0.03, 3)),
            knob_s: Part::new(m, knob(0.075, 0.15)),
            knob: Part::new(m, knob(0.085, 0.17)),
            knob_l: Part::new(m, knob(0.10, 0.18)),
            cue_btn: Part::new(m, mesh::rounded_box([0.16, 0.06, 0.10], 0.02, 2)),
            fader_cap: Part::new(m, mesh::rounded_box([0.20, 0.15, 0.26], 0.03, 3)),
            xf_cap: Part::new(m, mesh::rounded_box([0.26, 0.15, 0.20], 0.03, 3)),
            fader_line: Part::new(m, mesh::rounded_box([0.17, 0.004, 0.016], 0.001, 1)),
            meter_q: Part::new(m, mesh::quad_up(0.03, 0.92)),
            screen_q: Part::new(m, mesh::quad_up(0.50, 0.25)),
            fx_btn: Part::new(m, mesh::rounded_box([0.14, 0.04, 0.065], 0.015, 2)),
            on_off: Part::new(
                m,
                lathe(&[[0.0, 0.07], [0.09, 0.065], [0.10, 0.05], [0.10, 0.05], [0.10, 0.0]], 32, false),
            ),
            toggle: Part::new(m, mesh::rounded_box([0.05, 0.05, 0.045], 0.012, 2)),
        }
    }
}

#[derive(Clone)]
pub struct Booth {
    table: Part,
    pub drift: f32,
    lamp: f32,
    club: f32,
    pub extra: f32,
    pub leds: f32,
    zoom: f32,
    detail: bool,
    clock: super::rx::ClkAcc,
}
impl Default for Booth {
    fn default() -> Self {
        Self {
            table: Part::default(),
            drift: 1.0,
            lamp: 1.0,
            club: 1.0,
            extra: 1.0,
            leds: 1.0,
            zoom: 1.0,
            detail: false,
            clock: Default::default(),
        }
    }
}
impl Booth {
    pub fn params(extra: Option<ParamDef>) -> Vec<ParamDef> {
        let mut v = vec![
            param("drift", "Drift", 0.0, 2.0, 1.0),
            param("lamp", "Booth lamp", 0.3, 2.0, 1.0),
            param("club", "Club lights", 0.0, 2.0, 1.0),
        ];
        let paired = extra.is_some();
        v.extend(extra);
        v.extend([param("leds", "LED glow", 0.3, 2.0, 1.0), param("zoom", "Camera distance", 0.5, 2.0, 1.0)]);
        // Groovebox shares the table but has its own camera.
        if paired {
            v.push(param("detail", "Detail shots", 0.0, 1.0, 0.0));
        }
        v
    }
    pub fn set(&mut self, v: &[f32]) {
        let v = if let [_, _, _, _, _, _, detail] = v {
            self.detail = *detail >= 0.5;
            &v[..6]
        } else {
            self.detail = false;
            v
        };
        if let [drift, lamp, club, extra @ .., leds, zoom] = v {
            self.drift = *drift;
            self.lamp = *lamp;
            self.club = *club;
            self.extra = extra.first().copied().unwrap_or(1.0);
            self.leds = *leds;
            self.zoom = *zoom;
        }
    }
    /// An alternate cut list for short visits. Track the active player
    /// without advancing the mixer handover or the decks' transport.
    pub fn shot(&self, mix: Mix, cdj: bool) -> (usize, usize, f32, f32) {
        if !self.detail {
            return mix.shot(cdj, self.drift);
        }
        let shots = if cdj { [2, 1, 3, 5] } else { [6, 1, 3, 2] };
        let shot = shots[(mix.bar / 4.0) as usize % shots.len()];
        let u = mix.bar.rem_euclid(4.0) / 4.0;
        (shot, mix.playing, u, -(PI * u).cos() * self.drift)
    }

    pub fn build(&mut self, m: &mut Vec<MeshData>) {
        self.table = Part::new(m, mesh::rounded_box([14.0, 0.5, 5.6], 0.06, 3));
    }
    pub fn table(&self, out: &mut Frame) {
        self.table.at(out, [0.0, -0.25, 0.4], Finish([0.03, 0.027, 0.025], 0.0, 0.5, 0.0));
    }
    pub fn frame(&mut self, rx: &Rx, pal: &Pal, out: &mut Frame) {
        self.table(out);
        let hue = rx.beat_s / 512.0;
        let swing = (rx.beat_s * TAU / 128.0).sin();
        let gain = rx.gain(0.9, 1.15);
        let (a, b) = (pal.hue(hue), pal.hue(hue + 0.37));
        out.g[0] = [self.clock.step(rx.clk, 1.0), hue, self.club, self.club * (0.6 + 0.4 * gain)];
        out.g[1] = [rx.bass_fast, rx.mid_fast, rx.high_fast, rx.kick];
        out.g[12] = [0.6, 7.5, -3.6, 9.0];
        out.g[13] = [-7.0 + 3.0 * swing, 5.0, 9.0, 9.0];
        out.g[14] = [7.0 + 3.0 * swing, 5.0, 9.0, 9.0];
        out.g[15] = [-7.0, 3.0, -6.0, 8.0];
        let rgb = |[r, g, b]: V3, k: f32, w: f32| [r * k, g * k, b * k, w];
        out.g[16] = rgb([1.0, 0.86, 0.7], 2.3 * self.lamp, 0.0);
        out.g[17] = rgb(a, 1.6 * self.club * gain, 0.0);
        out.g[18] = rgb(b, 1.6 * self.club * gain, 0.0);
        out.g[19] = rgb([0.35, 0.45, 0.7], 0.35, 0.0);
        out.g[20] = rgb([1.0, 0.9, 0.78], 0.5 * self.lamp, 0.0);
        out.g[21] = rgb(a, 0.5 * self.club, 0.6 + swing * 0.5);
        out.g[22] = rgb(b, 0.5 * self.club, -0.6 + swing * 0.5);
        // Bake the distant fixture positions once per frame, out of the
        // fragment loop. Their light levels follow individual bands.
        for (j, slot) in out.g[32..68].iter_mut().enumerate() {
            let h = |salt| super::lit::h(j as i32, salt);
            let x = h(1);
            *slot = [
                3.0 * x - 1.5,
                0.58 * h(2).powi(2) - 0.08,
                0.018 + 0.042 * h(3),
                (0.25 + 0.75 * rx.spec_at(x)) / (0.4 + h(3)),
            ];
        }
    }
    // Analytic rails also give an immediate cut-in. Keep the low shots
    // above the controls even at the closest camera setting.
    pub fn camera(&self, out: &mut Frame, look: V3, offset: V3, min_y: f32) {
        let zoom = self.zoom.max((min_y - look[1]) / offset[1]);
        out.cam = Cam { pos: add(look, mul(offset, zoom)), look, fov: 52.0 };
    }
}

#[derive(Clone, Copy)]
pub struct Mix {
    pub bar: f32,
    pub cycle: i32,
    pub playing: usize,
}
impl Mix {
    pub fn at(rx: &Rx) -> Self {
        let bars = rx.beat_s * 0.25;
        let cycle = (bars / 32.0).floor() as i32;
        Self { bar: bars.rem_euclid(32.0), cycle, playing: cycle.rem_euclid(2) as usize }
    }
    // Both camera scripts follow the same handover, with one extra
    // close-up of the incoming player's pitch slider on CDJ.
    pub fn shot(self, cdj: bool, drift: f32) -> (usize, usize, f32, f32) {
        let ends: &[f32] =
            if cdj { &[8., 12., 16., 20., 22., 24., 26., 28., 32.] } else { &[8., 12., 16., 20., 24., 26., 28., 32.] };
        let i = ends.iter().position(|&end| self.bar < end).unwrap_or(0);
        let from = if i == 0 { 0.0 } else { ends[i - 1] };
        let u = (self.bar - from) / (ends[i] - from);
        let deck = if (20.0..28.0).contains(&self.bar) { 1 - self.playing } else { self.playing };
        (i, deck, u, -(PI * u).cos() * drift)
    }
}

pub fn mx(x: f32, z: f32, y: f32) -> V3 {
    panel([0.0, 1.08, 0.0], x - 166.5, z - 207.0, y)
}
pub fn mixer_shot(faders: bool, sw: f32) -> (V3, V3) {
    if faders {
        (mx(180., 167., 0.), [0.5 - 0.32 * sw, 2.95, -1.78])
    } else {
        (mx(213., 291., 0.), [-0.27 * sw - 0.12, 1.52, -0.88])
    }
}

#[derive(Clone, Default)]
pub struct Mixer {
    parts: Parts,
    filter: [f32; 4],
    meters: [f32; 6],
    fx: f32,
}
impl Mixer {
    pub fn reset(&mut self) {
        self.filter = [0.; 4];
        self.meters = [0.; 6];
        self.fx = 0.;
    }
    pub fn build(&mut self, m: &mut Vec<MeshData>) {
        self.parts = Parts::build(m);
    }
    pub fn draw(&mut self, out: &mut Frame, rx: &Rx, mc: Mix, dt: f32, leds: f32) {
        self.perform(out, rx, mc, dt, leds, None);
    }
    // In the stage shows the performer's hands take over the faders.
    pub fn perform(&mut self, out: &mut Frame, rx: &Rx, mc: Mix, dt: f32, leds: f32, hands: Option<f32>) {
        let w = mc.bar;
        let (p, n) = (1 + mc.playing, 2 - mc.playing);
        let mut fader = [0.0; 4];
        fader[p] = 1.0 - smooth01((w - 28.0) / 4.0);
        fader[n] = smooth01((w - 24.0) / 4.0);
        if hands.is_some() {
            fader = [rx.bass_fast, rx.mid_fast, rx.mh_fast, rx.high_fast];
        }
        let mut low = [0.0; 4];
        low[p] = -smooth01((w - 28.0) * 2.0);
        low[n] = -1.0 - low[p];
        self.filter[p] = follow(self.filter[p], rx.tension * 0.85, 2., 10., dt);
        self.filter[n] = follow(self.filter[n], 0., 4., 4., dt);
        if rx.dropped {
            self.fx = 1.0;
        }
        self.fx = (self.fx - dt * rx.bpm.clamp(60., 200.) / 240.).max(0.);
        // On the deck close-ups read the eased bands directly. The slower
        // follower supplies a falling peak, so the next hit has room to climb.
        let close = hands.is_none();
        let body = if close {
            (0.045 + 0.26 * rx.bass_fast + 0.19 * rx.mid_fast + 0.11 * rx.high_fast + 0.58 * rx.kick).min(1.)
        } else {
            (0.32 + 0.5 * rx.bass_fast + 0.35 * rx.mid_fast + 0.15 * rx.high_fast).min(1.)
        };
        // The printed windows are 4.4 mm wide. Use their full aperture
        // here and preserve the original 3 mm strips in the robot booths.
        let meter = |x, z| Xf::trs(mx(x, z, 0.2), euler(0., 0., 0.), [if close { 1.4 } else { 1. }, 1., 1.]);
        let mut mix_level: f32 = 0.;
        let m = &self.parts;
        m.body.print(out, Xf::t(mx(166.5, 207., -50.)), Finish([0.025, 0.025, 0.027], 0.5, 0.45, 0.), 2.);
        for c in 0..4 {
            let x = 98.5 + 45. * c as f32;
            let val = body * fader[c] * (1. + 0.35 * low[c]) * (1. - 0.25 * self.filter[c]);
            mix_level = mix_level.max(val);
            self.meters[c] = if close {
                val.max(self.meters[c] - 0.83 * dt)
            } else {
                follow(self.meters[c], val, 20., 4., dt)
            };
            m.toggle.at(out, mx(x + if c == 1 || c == 2 { 8. } else { 0. }, 387., 2.), CAP);
            m.knob_s.dial(out, mx(x, 360., 0.), BLACK, 0.075, 0.);
            for z in [330., 300., 270.] {
                m.knob_s.dial(out, mx(x - 3., z, 0.), BLACK, 0.075, if z == 270. { low[c] } else { 0. });
            }
            m.knob_l.dial(out, mx(x, 235., 0.), SILVER, 0.10, self.filter[c]);
            let cue = c == n && (20.0..28.0).contains(&w);
            m.cue_btn.button(
                out,
                Xf::t(mx(x, 205., 1.)),
                [0.25, 0.12, 0.03],
                0.3,
                [3.2, 1.1, 0.1],
                leds * if cue { 1. } else { 0.04 },
            );
            let z = 70. + 100. * fader[c];
            m.fader_cap.at(out, mx(x, z, 6.), CAP);
            m.fader_line.at(out, mx(x, z, 13.6), LINE);
            m.toggle.at(out, mx(x, 52.5, 2.), CAP);
            let level = if close { val } else { self.meters[c] };
            // Light spilling onto the print follows the live segments. The
            // falling peak is a single LED and stays inside the aperture.
            if close {
                out.g[10][c] = level;
            }
            m.meter_q.mode(out, meter(x + 14., 307.), [4., level, leds, self.meters[c]], [0.; 4]);
        }
        let cross = 166. + 45. * hands.unwrap_or(0.);
        m.xf_cap.at(out, mx(cross, 25., 6.), CAP);
        m.fader_line.draw(out, Xf::tr(mx(cross, 25., 13.6), euler(0., 90., 0.)), LINE);
        for (x, z, v) in [
            (22., 375., -0.4),
            (54., 375., 0.),
            (54., 345., 0.),
            (22., 345., 0.),
            (312., 380., -0.2),
            (312., 148., 0.5),
        ] {
            m.knob_s.dial(out, mx(x, z, 0.), BLACK, 0.075, v);
        }
        for i in 0..6 {
            let on = i == 5 && rx.tension > 0.2;
            m.fx_btn.led(
                out,
                Xf::t(mx(18. + (i % 3) as f32 * 20., 262. - (i / 3) as f32 * 16., 1.)),
                [2.4, 2.6, 3.],
                leds * if on { 1. } else { 0.03 },
            );
        }
        for (x, z, v) in [
            (38., 212., 0.2 + 0.5 * rx.tension),
            (38., 150., -0.6),
            (38., 112., 0.3),
            (278., 380., 0.44),
            (278., 148., -0.2),
        ] {
            m.knob.dial(out, mx(x, z, 0.), BLACK, 0.085, v);
        }
        let master = self.meters[1].max(self.meters[2]) * 0.95 + 0.05 * rx.kick;
        for (i, x) in [284., 300.].into_iter().enumerate() {
            let band = rx.spec_at(0.2 + 0.5 * i as f32);
            let level = if close {
                let val = (mix_level * (0.92 + 0.22 * band)).min(1.);
                self.meters[4 + i] = val.max(self.meters[4 + i] - 0.83 * dt);
                out.g[11][i] = val;
                out.g[11][2] = leds;
                val
            } else {
                let val = master * (0.96 + 0.04 * band);
                self.meters[4 + i] = follow(self.meters[4 + i], val, 22., 4., dt);
                self.meters[4 + i]
            };
            m.meter_q.mode(out, meter(x, 296.), [4., level, leds, self.meters[4 + i]], [0.; 4]);
        }
        m.screen_q.mode(out, Xf::t(mx(292., 209., 0.3)), [5., (0.9 + 1.4 * self.fx) * leds, 0., 0.], [0.; 4]);
        for x in [275., 292., 309.] {
            m.fx_btn.at(out, mx(x, 182., 1.), CAP);
        }
        m.knob_l.dial(out, mx(292., 106., 0.), BLACK, 0.10, 0.2);
        m.on_off.button(
            out,
            Xf::t(mx(304., 52., 0.)),
            [0.05, 0.08, 0.16],
            0.3,
            [0.4, 1.2, 3.5],
            (0.05 + self.fx) * leds,
        );
        m.fx_btn.led(
            out,
            Xf::t(mx(272., 50., 1.)),
            [1.5, 1.5, 1.6],
            leds * if rx.beat_s.rem_euclid(1.) < 0.15 { 1. } else { 0.05 },
        );
    }
}
