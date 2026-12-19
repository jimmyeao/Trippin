//! glass_orb_3d: a clear glass orb hanging over a black mirror floor, five
//! neon rings turning inside it. The rings light the room, the glass
//! catches their reflections, and every four bars they re-form into a new
//! figure.
//!  - Shape: the figure changes every 4 bars, morphing over a beat: stacked
//!    latitude bands (a striped orb), meridians (a globe), a tumbling
//!    gyroscope, a bullseye facing the camera. Each ring's neon draws round
//!    with its band, and the rings swell on the kick.
//!  - Motion: the figure turns on the energy clock, reversing with each
//!    8-bar phrase; the gyroscope's rings tumble on their own axes.

use std::f32::consts::PI;

use super::lit::{self, Lit, Look, pulse, scale3, smooth01, wrap};
use super::mesh::{self, MeshData, V3, add, mul};
use super::rx::{Rx, follow, repeat};
use super::show::{Frame, Pal, Show};
use super::xf::{M3, Xf, euler, m3_mul};
use crate::showparams::ParamDef;

const N: usize = 5;
const R: f32 = 1.2;
const ORB: f32 = 1.55;
const CENTRE: V3 = [0.0, 2.1, 0.0];
const FORMS: i32 = 4;

const M_FLOOR: usize = 0;
const M_ORB: usize = 1;
const M_RING: usize = 2;
const M_CAP: usize = 3;
const M_CABLE: usize = 4;

const LOOK: Look = Look { classic_a: [1.0, 0.3, 0.75], classic_b: [0.3, 0.9, 1.0], spots: [0.2, 0.7, 0.2] };

/// A ring's pose in the orb: rotation (its circle is in the local xy
/// plane), centre offset, scale.
#[derive(Clone, Copy)]
struct Pose {
    r: M3,
    at: V3,
    s: f32,
}

fn lerp_m3(a: &M3, b: &M3, t: f32) -> M3 {
    let m: M3 = std::array::from_fn(|i| std::array::from_fn(|j| a[i][j] + (b[i][j] - a[i][j]) * t));
    // Back to a rotation (Gram-Schmidt on the columns).
    let col = |j: usize| [m[0][j], m[1][j], m[2][j]];
    let x = mesh::norm(col(0));
    let y0 = col(1);
    let y = mesh::norm(mesh::sub(y0, mul(x, mesh::dot(x, y0))));
    let z = mesh::cross(x, y);
    [[x[0], y[0], z[0]], [x[1], y[1], z[1]], [x[2], y[2], z[2]]]
}

pub struct GlassOrb {
    lit: Lit,
    turn: f32,
    tumble: f32,
    last_travel: Option<f32>,
    kick: f32,
    share: [f32; N],
    swell: [f32; N],
}

impl Default for GlassOrb {
    fn default() -> Self {
        Self { lit: Lit::default(), turn: 0.0, tumble: 0.0, last_travel: None, kick: 0.0, share: [1.0; N], swell: [0.0; N] }
    }
}

impl GlassOrb {
    /// Ring j in figure `form`.
    fn pose(&self, form: i32, j: usize) -> Pose {
        let jf = j as f32;
        let flat = euler(90.0, 0.0, 0.0);
        match wrap(form, FORMS) {
            // Latitude bands: horizontal rings stacked up the sphere.
            0 => {
                let y = (jf - 2.0) * 0.42 * R;
                let s = (1.0 - (y / R) * (y / R)).max(0.05).sqrt();
                Pose { r: m3_mul(&euler(0.0, self.turn, 0.0), &flat), at: [0.0, y, 0.0], s }
            }
            // Meridians: vertical rings fanned round the axis.
            1 => Pose { r: euler(0.0, self.turn + jf * 36.0, 0.0), at: [0.0; 3], s: 1.0 },
            // A gyroscope: nested rings each tumbling on its own axis.
            2 => {
                let mut q = euler(0.0, self.turn, 0.0);
                for k in 0..=j {
                    let a = self.tumble * (1.0 + 0.4 * k as f32) * if k % 2 == 0 { 1.0 } else { -1.0 };
                    q = m3_mul(&q, &if k % 2 == 0 { euler(a, 0.0, 0.0) } else { euler(0.0, a, 0.0) });
                }
                Pose { r: q, at: [0.0; 3], s: 1.0 - 0.15 * jf }
            }
            // A bullseye: concentric rings facing the camera, slowly rolling.
            _ => Pose { r: euler(0.0, 0.0, self.turn * 0.5 + jf * 20.0), at: [0.0; 3], s: 1.0 - 0.17 * jf },
        }
    }
}

impl Show for GlassOrb {
    fn shader(&self) -> &'static str {
        lit::SHADER
    }

    fn build(&mut self) -> Vec<MeshData> {
        let m = vec![
            mesh::rounded_box([60.0, 0.2, 60.0], 0.0, 1),
            mesh::sphere(ORB, 96, 64),
            mesh::lit_tube(&mesh::circle(R, 160, 90.0), 0.035, 160, 12),
            mesh::tube(&[[0.0, 0.0, 0.0], [0.0, 0.16, 0.0]], &[0.16, 0.12], 24),
            mesh::tube(&[[0.0, 0.0, 0.0], [0.0, 12.0, 0.0]], &[0.012, 0.012], 8),
        ];
        self.lit.meshes(m)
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
        let travel = self.lit.travel;
        let mut dtr = self.last_travel.map_or(0.0, |l| travel - l);
        if dtr < 0.0 {
            dtr += 4096.0;
        }
        self.last_travel = Some(travel);
        let swing = (b / 32.0 * PI).sin();
        self.turn = repeat(self.turn + dtr * 14.0 * swing, 360.0);
        self.tumble = repeat(self.tumble + dtr * 11.0, 360.0);

        // The figure: every 4 bars (8 in breakdowns), morphing over a beat.
        let span = if calm > 0.5 { 32.0 } else { 16.0 };
        let form = (b / span).floor() as i32;
        let into = smooth01((b - form as f32 * span) / 1.0);
        let ph = b - b.floor();
        let band = [rx.bass_fast, rx.mid_fast, rx.mh_fast, rx.high_fast, rx.mid_fast];
        let cast = self.lit.knobs.cast;
        let accent = if repeat(b, 4.0) < 1.0 { 1.0 } else { 0.65 };
        let amp = (0.45 + 0.9 * self.kick) * accent * (1.0 - calm);

        Lit::draw(out, M_FLOOR, Xf::t([0.0, -0.1, 0.0]), lit::BLACK);
        let top = add(CENTRE, [0.0, ORB, 0.0]);
        Lit::draw(out, M_CAP, Xf::t(add(top, [0.0, -0.04, 0.0])), lit::STEEL);
        Lit::draw(out, M_CABLE, Xf::t(add(top, [0.0, 0.1, 0.0])), lit::CABLE);

        for j in 0..N {
            let a = self.pose(form - 1, j);
            let c = self.pose(form, j);
            let r = lerp_m3(&a.r, &c.r, into);
            let at = mesh::lerp3(a.at, c.at, into);
            self.swell[j] = follow(self.swell[j], 0.07 * (band[j] * 1.2).clamp(0.0, 1.0) + 0.06 * self.kick, 14.0, 3.5, dt);
            let s = (a.s + (c.s - a.s) * into) * (1.0 + self.swell[j]);
            let m = Xf::trs(add(CENTRE, at), r, [s, s, s]);

            let mut want = 0.35 + 0.65 * (band[j] * 1.3).clamp(0.0, 1.0);
            want += (1.0 - want) * calm;
            want += (0.15 - want) * rx.tension * 0.7;
            want += (1.0 - want) * rx.impact;
            self.share[j] = follow(self.share[j], want, 10.0, 2.5, dt);
            let mut wave = pulse(ph, j as f32 / N as f32 * 0.45) * amp;
            wave += (0.6 - wave) * calm;
            let level = (0.35 + wave) * gain * (1.0 + rx.impact * 0.8) * 2.4;
            let col = if j % 2 == 0 { self.lit.col_a } else { self.lit.col_b };
            Lit::draw_emit(out, M_RING, m, lit::NEON, Lit::emit(col, level, self.share[j]));

            // The lit arc as 5 chords of light.
            const C: usize = 5;
            let lc = scale3(col, level * cast * 0.6 / C as f32 * 3.0);
            for k in 0..C {
                let a0 = (90.0 - 360.0 * self.share[j] * k as f32 / C as f32).to_radians();
                let a1 = (90.0 - 360.0 * self.share[j] * (k + 1) as f32 / C as f32).to_radians();
                let p0 = m.point([a0.cos() * R, a0.sin() * R, 0.0]);
                let p1 = m.point([a1.cos() * R, a1.sin() * R, 0.0]);
                self.lit.light(p0, p1, lc, 0.03);
            }
        }
        // A soft bar overhead gives the glass its highlight.
        self.lit.light([-2.5, 7.0, -2.0], [2.5, 7.0, -2.0], scale3([0.8, 0.85, 0.9], 1.0 + 0.6 * calm), 0.5);
        self.lit.finish(out, rx, pal, 40.0, 0.002, 0.025, 0.7);
        // The glass last, over the rings.
        let tint = lit::mix3(self.lit.col_a, self.lit.col_b, 0.5);
        Lit::draw_add(out, M_ORB, Xf::t(CENTRE), lit::GLASS, [tint[0] * 0.3, tint[1] * 0.3, tint[2] * 0.3, 1.0]);

        let sb = self.lit.shot(b);
        let th = (travel * 1.2).to_radians();
        let (rad, y, look): (f32, f32, V3) = match wrap(sb, 3) {
            1 => (4.6, 1.2, add(CENTRE, [0.0, -0.2, 0.0])),
            2 => (6.0, 4.4, CENTRE),
            _ => (5.4, 2.4, CENTRE),
        };
        let pos = [th.sin() * rad, y, -th.cos() * rad];
        self.lit.camera(out, pos, look, dt, 2.0, 45.0);
    }
}

