//! moving_heads_3d: a ring of sixteen moving-head fixtures hung in the
//! smoke, facing the room, firing beams in formations: a burst outward,
//! converging on a point, a fan up, a travelling wave, crossing pairs, a
//! tunnel. A new formation every 4 bars, the heads swinging into it over a
//! beat, as a lighting desk would run them.
//!  - Shape: the formation is the shape; the beams' zoom opens with the
//!    eased kick and bass.
//!  - Motion: each formation sweeps on phrase-length sines and the energy
//!    clock (the wave travels round the ring); a dimmer chase runs round
//!    the ring on every beat, accented on the bar's one.
//!  - Breakdowns: the chase stops, the beams breathe together and slow.

use std::f32::consts::{PI, TAU};

use super::lit::{self, Lit, Look, Spot, pulse, scale3, smooth01, wrap};
use super::mesh::{self, MeshData, V3, add, mul, norm, sub};
use super::rx::{Rx, follow, repeat};
use super::show::{Frame, Pal, Show};
use super::xf::{Xf, euler, look_rotation, m3_apply};
use crate::showparams::ParamDef;

const N: usize = 24;
const RING: f32 = 4.2;
const CENTRE: V3 = [0.0, 4.2, 4.0];
const FORMS: i32 = 6;
const BEAM_LEN: f32 = 14.0;

const M_FLOOR: usize = 0;
const M_BODY: usize = 1;
const M_LENS: usize = 2;
const M_CONE: usize = 3;
const M_HOOP: usize = 4;
const M_GLOW: usize = 5;

const LOOK: Look = Look { classic_a: [1.0, 0.2, 0.6], classic_b: [0.25, 0.45, 1.0], spots: [0.0, 0.5, 0.15] };
/// Gobo per formation (0 open; lit.wgsl `gobo`).
const GOBO: [f32; FORMS as usize] = [0.0, 0.0, 0.0, 2.0, 0.0, 3.0];

pub struct MovingHeads {
    lit: Lit,
    last_travel: Option<f32>,
    sweep: f32,
    kick: f32,
    zoom: f32,
    level: [f32; N],
}

impl Default for MovingHeads {
    fn default() -> Self {
        Self { lit: Lit::default(), last_travel: None, sweep: 0.0, kick: 0.0, zoom: 0.0, level: [0.5; N] }
    }
}

/// Fixture k's place on the ring and its outward direction (in the ring's
/// plane, which faces -z, the room).
fn place(k: usize) -> (V3, V3) {
    let a = TAU * k as f32 / N as f32 + PI / 2.0;
    let u = [a.cos(), a.sin(), 0.0];
    (add(CENTRE, mul(u, RING)), u)
}

impl MovingHeads {
    /// Where head k points in formation `form` (unit vector).
    fn aim(&self, form: i32, k: usize, b: f32) -> V3 {
        let (p, u) = place(k);
        let fwd = [0.0, 0.0, -1.0];
        let kf = k as f32;
        let sw = self.sweep;
        let d = match wrap(form, FORMS) {
            // Burst: straight out from the ring, leaning into the room.
            0 => add(mul(u, 0.95), mul(fwd, 0.22 + 0.18 * (b / 16.0 * PI).sin())),
            // Converge: every beam onto one point that drifts in front.
            1 => {
                let t = [3.0 * (b / 16.0 * PI).sin(), CENTRE[1] + 1.5 * (b / 24.0 * PI).cos(), -1.0];
                sub(t, p)
            }
            // Fan up: a spread fan sweeping side to side.
            2 => {
                let x = (kf / (N - 1) as f32 - 0.5) * 1.6 + 0.6 * (b / 16.0 * PI).sin();
                [x, 1.0, -0.35]
            }
            // Wave: the lean travels round the ring on the energy clock.
            3 => {
                let a = TAU * kf / N as f32 * 2.0 - sw * 0.6;
                add(mul(u, 0.35 + 0.55 * (0.5 + 0.5 * a.sin())), mul(fwd, 0.8))
            }
            // Cross: neighbours swing across each other.
            4 => {
                let s = if k % 2 == 0 { 1.0 } else { -1.0 };
                let x = s * (0.55 + 0.35 * (b / 8.0 * PI).sin());
                [x, 0.25 * (b / 12.0 * PI + kf).sin(), -0.75]
            }
            // Tunnel: nearly at the room, a tube of light that twists.
            _ => {
                let tw = euler(0.0, 0.0, 25.0 * (b / 32.0 * PI).sin());
                add(fwd, mul(m3_apply(&tw, u), 0.16))
            }
        };
        norm(d)
    }
}

impl Show for MovingHeads {
    fn shader(&self) -> &'static str {
        lit::SHADER
    }

    fn build(&mut self) -> Vec<MeshData> {
        let lens = mesh::tube(&[[0.0, 0.0, 0.0], [0.0, 0.0, 0.03]], &[0.13, 0.13], 24);
        let m = vec![
            mesh::rounded_box([60.0, 0.2, 60.0], 0.0, 1),
            mesh::rounded_box([0.36, 0.36, 0.5], 0.08, 3),
            lens,
            mesh::cone(32),
            mesh::lit_tube(&mesh::circle(RING, 128, 90.0), 0.07, 128, 12),
            mesh::plane(1.0, 1.0),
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
        self.sweep = repeat(self.sweep + dtr * (1.0 - 0.6 * calm), 4096.0);

        let form = (b / 16.0).floor() as i32;
        let into = smooth01(b - form as f32 * 16.0);
        self.zoom = follow(self.zoom, (0.6 * self.kick + 0.4 * rx.bass_fast) * (1.0 - calm), 18.0, 4.0, dt);
        let half = 3.4 + 3.0 * self.zoom + 1.5 * calm;
        let ph = b - b.floor();
        let accent = if repeat(b, 4.0) < 1.0 { 1.0 } else { 0.6 };
        let gobo_a = GOBO[wrap(form - 1, FORMS) as usize];
        let gobo_b = GOBO[wrap(form, FORMS) as usize];
        let cast = self.lit.knobs.cast;
        let breath = 0.55 + 0.25 * (b / 8.0 * PI).sin();

        // The camera first: the lens glows face it. Mostly square on to the
        // ring, as the rig is seen from the floor; the other shots lean in.
        let sb = self.lit.shot(b);
        let th = (travel * 0.5).to_radians();
        let (pos, look): (V3, V3) = match wrap(sb, 3) {
            1 => ([-4.5 + th.sin(), 1.4, -9.5], [0.0, 4.4, 2.0]),
            2 => ([th.sin() * 1.2, CENTRE[1] - 2.2, -10.0], [0.0, CENTRE[1] + 0.6, 4.0]),
            _ => ([th.sin() * 1.2, CENTRE[1] + 0.3, -12.5], CENTRE),
        };
        self.lit.camera(out, pos, look, dt, 1.5, 55.0);
        let cam = out.cam.pos;
        // An even haze: these beams read as smooth shafts, not clouds.
        out.g[10][0] = 0.3;
        Lit::draw(out, M_FLOOR, Xf::t([0.0, -2.6, 0.0]), lit::BLACK);
        Lit::draw(out, M_HOOP, Xf::t(add(CENTRE, [0.0, 0.0, 0.35])), lit::STEEL);
        for k in 0..N {
            let a = self.aim(form - 1, k, b);
            let c = self.aim(form, k, b);
            let dir = norm(mesh::lerp3(a, c, into));
            let (p, _) = place(k);
            // The chase: one way round on even bars, back on odd ones.
            let bar = (b / 4.0).floor() as i32;
            let order = if wrap(bar, 2) == 0 { k as f32 / N as f32 } else { 1.0 - k as f32 / N as f32 };
            let chase = pulse(ph, order * 0.6) * accent;
            let mut want = (0.3 + 0.9 * chase) * (0.7 + 0.5 * rx.energy) + rx.impact;
            want += (breath - want) * calm;
            self.level[k] = follow(self.level[k], want, 30.0, 6.0, dt);
            let lv = self.level[k] * gain;
            // A gradient round the ring between the palette's two ends.
            let ga = TAU * k as f32 / N as f32;
            let w = 0.5 + 0.5 * (ga + 0.4).cos();
            let pc = pal.hue(0.08 + 0.4 * w);
            let col = lit::mix3(lit::mix3(self.lit.col_a, self.lit.col_b, w), pc, self.lit.knobs.use_palette);
            let lens_at = add(p, mul(dir, 0.27));
            let s = Spot {
                pos: lens_at,
                dir,
                half,
                gobo: gobo_a,
                gobo_b,
                blend: into,
                rot: self.sweep * 0.3 + k as f32,
                col: scale3(col, lv * 3.2),
            };
            Lit::beam(out, M_CONE, &s, BEAM_LEN);
            let rot = look_rotation(dir, [0.0, 1.0, 0.0]);
            Lit::draw(out, M_BODY, Xf::tr(p, rot), lit::STEEL);
            Lit::draw_emit(out, M_LENS, Xf::tr(lens_at, rot), lit::BULB, Lit::emit(col, lv * 4.0, 1.0));
            self.lit.light(lens_at, lens_at, scale3(col, lv * cast * 0.6), 0.13);
            // The lens as seen from the floor: a hot disc in a soft glow,
            // brightest looking down the beam.
            let to_cam = norm(sub(cam, lens_at));
            let face = look_rotation(mul(to_cam, -1.0), [0.0, 1.0, 0.0]);
            let on = 0.5 + 0.5 * mesh::dot(to_cam, dir).max(0.0);
            let gs = 1.25 + 0.3 * self.zoom;
            let gc = lit::mix3(col, [1.0, 1.0, 1.0], 0.05);
            let gl = lv * on * 2.2;
            Lit::draw_add(out, M_GLOW, Xf::trs(add(lens_at, mul(to_cam, 0.3)), face, [gs, gs, 1.0]), lit::GLOW, [gc[0] * gl, gc[1] * gl, gc[2] * gl, 0.9]);
        }
        self.lit.finish(out, rx, pal, 60.0, 0.002, 0.05, 1.0);
    }
}
