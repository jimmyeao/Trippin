//! chains_3d: `unity_chains` (ChainsShow.cs) natively. Steel chains and
//! barbed wire hanging in the dark in front of red light bars, swinging
//! with the music.
//!  - Shape: the chains and wires bend and swing: each takes a push on every
//!    kick (alternate ones the other way) and swings back; the bass lifts
//!    the swing; a white bar low across the frame is a level meter.
//!  - Motion: the strands twist slowly on the energy clock, turning back
//!    with the phrase; a wave of light runs across the red bars behind them
//!    on every beat (back every two bars).
//!  - Breakdown: the swinging dies to a slow sway; the bars glow steadily.

use std::f32::consts::PI;

use super::lit::{self, Lit, Look, h, pulse, scale3, wrap};
use super::mesh::{self, MeshData, V3, add, len, norm, sub};
use super::rx::{Rx, follow, repeat};
use super::show::{Frame, Pal, Show};
use super::xf::{Xf, euler, from_to, m3_apply, m3_mul};
use crate::showparams::ParamDef;

const N: usize = 9;
const LINKS: usize = 23;
const TOP: f32 = 7.6;
const PITCH: f32 = 0.30;
const SPACING: f32 = 0.95;
const WIRE: f32 = 7.2;
const SEG: f32 = WIRE / 12.0;

const M_LINK: usize = 0;
const M_WIRE: usize = 1;
const M_BARB: usize = 2;
const M_BACK: usize = 3;
const M_FLOOR: usize = 4;
const M_RED_BAR: usize = 5;
const M_METER: usize = 6;

const LOOK: Look = Look { classic_a: [1.0, 0.08, 0.06], classic_b: [1.0, 0.95, 0.92], spots: [0.0, 0.65, 0.75] };

/// The bent strand's offset at depth s (0 top .. 1 bottom), per unit swing.
fn bend(s: f32) -> f32 {
    s * s * (1.6 - 0.6 * s)
}

pub struct Chains {
    lit: Lit,
    x: [f32; N],
    sw: [f32; N],
    sv: [f32; N],
    zw: [f32; N],
    zv: [f32; N],
    kick: f32,
    twist: f32,
    last_travel: Option<f32>,
    meter_share: f32,
}

impl Default for Chains {
    fn default() -> Self {
        let x = std::array::from_fn(|i| (i as f32 - (N - 1) as f32 * 0.5) * SPACING + (h(i as i32, 3) - 0.5) * 0.2);
        Self {
            lit: Lit::default(),
            x,
            sw: [0.0; N],
            sv: [0.0; N],
            zw: [0.0; N],
            zv: [0.0; N],
            kick: 0.0,
            twist: 0.0,
            last_travel: None,
            meter_share: 1.0,
        }
    }
}

fn is_wire(i: usize) -> bool {
    i % 2 == 0
}

impl Show for Chains {
    fn shader(&self) -> &'static str {
        lit::SHADER
    }

    fn build(&mut self) -> Vec<MeshData> {
        // A link: a stadium loop of round bar.
        const L: f32 = 0.19;
        const R: f32 = 0.096;
        let pts: Vec<V3> = (0..=40)
            .map(|i| {
                let a = i as f32 / 40.0 * PI * 2.0;
                let y = a.sin() * R + if a.sin() >= 0.0 { L * 0.5 } else { -L * 0.5 };
                [a.cos() * R, y, 0.0]
            })
            .collect();
        let link = mesh::lit_tube(&pts, 0.035, 64, 10);
        // Barbed wire: two strands twisted round each other.
        let strand = |sgn: f32| -> Vec<V3> {
            (0..=60)
                .map(|i| {
                    let y = -(i as f32) / 60.0 * SEG;
                    let th = y * 22.0;
                    [sgn * th.cos() * 0.012, y, sgn * th.sin() * 0.012]
                })
                .collect()
        };
        let wire = MeshData::combine(vec![mesh::lit_tube(&strand(1.0), 0.012, 60, 6), mesh::lit_tube(&strand(-1.0), 0.012, 60, 6)]);
        // A barb: four short spikes splayed out.
        let spikes = (0..4)
            .map(|k| {
                let a = k as f32 * 90.0 + 45.0;
                let d = m3_apply(&euler(0.0, a, 0.0), [1.0, 0.0, 0.0]);
                let d = norm(add(d, [0.0, if k % 2 == 0 { 0.35 } else { -0.35 }, 0.0]));
                mesh::lit_tube(&[[0.0; 3], [d[0] * 0.17, d[1] * 0.17, d[2] * 0.17]], 0.008, 4, 5)
            })
            .collect();
        self.lit.meshes(vec![
            link,
            wire,
            MeshData::combine(spikes),
            mesh::rounded_box([30.0, 14.0, 0.2], 0.0, 1),
            mesh::rounded_box([30.0, 0.2, 16.0], 0.0, 1),
            mesh::lit_tube(&[[0.0, 0.3, 0.0], [0.0, 7.2, 0.0]], 0.03, 32, 10),
            mesh::lit_tube(&[[-3.0, 0.0, 0.0], [3.0, 0.0, 0.0]], 0.05, 64, 12),
        ])
    }

    fn params(&self) -> Vec<ParamDef> {
        Lit::params()
    }

    fn set_params(&mut self, v: &[f32]) {
        self.lit.set_params(v);
    }

    fn cut_in(&mut self) {
        self.lit.cut_in();
        self.last_travel = None;
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        let dt = dt.clamp(1e-4, 1.0 / 20.0);
        self.lit.tick(rx, pal, &LOOK, dt, out);
        let (b, calm) = (rx.beat_s, rx.calm);
        self.kick = rx.kick; // already a hit envelope (rx.rs): no second follow
        let gain = rx.gain(0.75, 1.3) * self.lit.knobs.glow;
        let ph = b - b.floor();
        let travel = self.lit.travel;
        let mut dtr = self.last_travel.map_or(0.0, |l| travel - l);
        if dtr < 0.0 {
            dtr += 4096.0;
        }
        self.last_travel = Some(travel);
        let phrase = (b / 32.0 * PI).sin();
        self.twist += dtr * 25.0 * phrase;
        // Trigger once on the rising edge, even before the envelope peaks.
        let hit = rx.kick_onset && calm < 0.5;
        let bi = b.floor() as i32;
        for i in 0..N {
            let ii = i as i32;
            let alt = if i % 2 == 0 { 1.0 } else { -1.0 };
            let slow = 0.12 * (b / 16.0 * PI + i as f32 * 0.9).sin();
            let lift = 0.1 * (rx.bass_fast * 1.3).clamp(0.0, 1.0) * (1.0 - calm);
            if hit {
                self.sv[i] += alt * (0.9 + 0.5 * h(ii.wrapping_add(bi), 6));
                self.zv[i] += (h(ii, bi) - 0.5) * 0.8;
            }
            let target = slow + lift * alt;
            self.sv[i] += ((target - self.sw[i]) * 9.0 - self.sv[i] * 2.2) * dt;
            self.zv[i] += (-self.zw[i] * 7.0 - self.zv[i] * 2.0) * dt;
            self.sw[i] += self.sv[i] * dt;
            self.zw[i] += self.zv[i] * dt;
        }

        Lit::draw(out, M_BACK, Xf::t([0.0, 4.0, 1.6]), lit::PANEL);
        Lit::draw(out, M_FLOOR, Xf::t([0.0, -0.1, -5.0]), lit::WET);
        let bar = (b / 4.0).floor() as i32;
        let back = wrap(bar >> 1, 2) == 1;
        let accent = if repeat(b, 4.0) < 1.0 { 1.0 } else { 0.6 };
        let amp = (0.5 + 0.9 * self.kick) * accent * (1.0 - calm);
        let cast = self.lit.knobs.cast;
        let (col_a, col_b) = (self.lit.col_a, self.lit.col_b);
        // Red bars between the strands, behind them.
        for i in 0..=N {
            if i % 2 == 1 && i != N {
                continue;
            }
            let x = (i as f32 - N as f32 * 0.5) * SPACING;
            let x01 = i as f32 / N as f32;
            let wave = pulse(ph, if back { 1.0 - x01 } else { x01 } * 0.5) * amp;
            let lv = (0.4 + wave + 0.4 * calm) * gain * 1.5;
            Lit::draw_emit(out, M_RED_BAR, Xf::t([x, 0.0, 1.1]), lit::NEON, Lit::emit(col_a, lv, 1.0));
            self.lit.light([x, 0.3, 1.1], [x, 7.2, 1.1], scale3(col_a, lv * cast * 0.6), 0.06);
        }
        // The meter, low across the front.
        let want = 0.12 + 0.88 * (rx.spec_at(0.1) * 1.5).clamp(0.0, 1.0);
        self.meter_share = follow(self.meter_share, want + (0.7 - want) * calm, 14.0, 3.0, dt);
        let m_lv = (0.7 + 0.5 * rx.lum) * gain * 1.6;
        Lit::draw_emit(out, M_METER, Xf::t([0.0, 1.0, -0.6]), lit::NEON, Lit::emit(col_b, m_lv, self.meter_share));
        self.lit.light([-3.0, 1.0, -0.6], [-3.0 + 6.0 * self.meter_share, 1.0, -0.6], scale3(col_b, m_lv * cast * 0.35), 0.05);
        // A cold top light for the steel.
        self.lit.light([-4.0, 8.0, -2.0], [4.0, 8.0, -2.0], [0.3, 0.32, 0.36], 0.8);
        // A white key from in front, high: the chrome's highlights.
        self.lit.light([-5.0, 6.5, -4.5], [5.0, 6.5, -4.5], scale3([0.76, 0.87, 1.0], 2.1 * cast), 1.22);
        self.lit.light([-6.0, 2.0, -3.5], [-6.0, 6.0, -3.5], scale3(col_b, 1.65 * cast), 1.25);
        self.lit.light([4.8, 0.7, -2.0], [4.8, 7.8, -2.0], scale3([0.44, 0.68, 1.0], 2.3 * cast), 1.15);

        let down = [0.0, -1.0, 0.0];
        for i in 0..N {
            // The pendulum carries the follow-through. Show the tension wave now,
            // with both ends pinned and neighbouring chains bowing apart.
            let bow = rx.kick * if i % 4 < 2 { 0.19 } else { -0.19 };
            let tw = bow * 106.0 + self.twist * if i % 2 == 0 { 1.0 } else { -0.7 } + i as f32 * 40.0;
            let top = [self.x[i], TOP, 0.0];
            let at = |s: f32, depth: f32| add(top, [self.sw[i] * bend(s) + bow * (PI * s).sin(), -depth, self.zw[i] * bend(s)]);
            if is_wire(i) {
                // Barbs along it, then the strand in 12 segments following the bend.
                for k in 0..24 {
                    let sk = (k as f32 + 0.5) / 24.0;
                    let tq = euler(0.0, tw + k as f32 * 47.0, 0.0);
                    Lit::draw(out, M_BARB, Xf::tr(at(sk, sk * WIRE), tq), lit::STEEL);
                }
                for k in 0..12 {
                    let (s0, s1) = (k as f32 / 12.0, (k + 1) as f32 / 12.0);
                    let (p0, p1) = (at(s0, s0 * WIRE), at(s1, s1 * WIRE));
                    let dir = sub(p1, p0);
                    let q = m3_mul(&from_to(down, norm(dir)), &euler(0.0, tw, 0.0));
                    let sc = len(dir) / SEG;
                    Lit::draw(out, M_WIRE, Xf::trs(p0, q, [1.0, sc, 1.0]), lit::STEEL);
                }
            } else {
                let total = LINKS as f32 * PITCH;
                for k in 0..LINKS {
                    let sk = (k as f32 + 0.5) * PITCH / total;
                    let p = at(sk, sk * total);
                    let ds = 0.02;
                    let p2 = at(sk + ds, (sk + ds) * total);
                    let q = m3_mul(&from_to(down, norm(sub(p2, p))), &euler(0.0, tw + (k % 2) as f32 * 90.0, 0.0));
                    Lit::draw(out, M_LINK, Xf::tr(p, q), lit::STRIP_CHROME);
                }
            }
        }
        self.lit.finish(out, rx, pal, 30.0, 0.003, 0.03, 0.6);

        let sb = self.lit.shot(b);
        let drift = (travel / 64.0 * PI * 2.0).sin();
        let (pos, look): (V3, V3) = match wrap(sb, 3) {
            1 => ([1.6 + drift * 0.6, 4.6, -3.9], [0.6, 4.2, 0.0]),
            2 => ([drift * 0.6, 2.1, -4.3], [0.0, 4.4, 0.0]),
            _ => ([drift * 0.8, 3.6, -5.1], [drift * 0.3, 3.6, 0.0]),
        };
        self.lit.camera(out, pos, look, dt, 2.0, 38.0);
        out.cam.pos[2] = out.cam.pos[2].min(-3.6);
    }
}
