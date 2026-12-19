//! A flight down a spiral of faceted chrome. Punch travels away from the eye.

use std::f32::consts::TAU;

use super::lit::{h, smooth01};
use super::mesh::{self, MeshData, V3, Vertex, add, sub};
use super::rx::{ClkAcc, Rx};
use super::show::{Cam, Draw, Frame, Geometry, Pal, Show};
use super::stage::{self, param};
use super::xf::{Xf, euler, m3_apply};
use crate::showparams::ParamDef;

fn crystal_mesh() -> MeshData {
    let mut m = MeshData::default();
    let point = |i: usize| {
        let (s, c) = (i as f32 * TAU / 6.0).sin_cos();
        [c * 0.5, 0.0, s * 0.5]
    };
    // Split every face. Sharing normals would turn the specular strips
    // into a smooth ball instead of little mirrors.
    for i in 0..6 {
        let (p, q) = (point(i), point((i + 1) % 6));
        for tri in [[[0.0, 1.6, 0.0], q, p], [[0.0, -0.96, 0.0], p, q]] {
            let n = mesh::norm(mesh::cross(sub(tri[1], tri[0]), sub(tri[2], tri[0])));
            for pos in tri {
                m.idx.push(m.verts.len() as u32);
                m.verts.push(Vertex { pos, n, uv: [0.0; 2] });
            }
        }
    }
    m
}
pub struct Crystals {
    travel: ClkAcc,
    spin: ClkAcc,
    history: [f32; 96],
    head: usize,
    phase: f32,
    bloom: f32,
    drop_age: f32,
    width: f32,
    crystal: f32,
    punch_amt: f32,
    spin_amt: f32,
    twist_amt: f32,
    roll: f32,
}

impl Default for Crystals {
    fn default() -> Self {
        Self {
            travel: Default::default(),
            spin: Default::default(),
            history: [0.0; 96],
            head: Default::default(),
            phase: Default::default(),
            bloom: Default::default(),
            drop_age: 16.0,
            width: 1.0,
            crystal: 1.0,
            punch_amt: 1.0,
            spin_amt: 1.0,
            twist_amt: 1.0,
            roll: 1.0,
        }
    }
}

impl Show for Crystals {
    fn shader(&self) -> &'static str {
        "crystals.wgsl"
    }

    fn geometry(&self) -> Geometry {
        Geometry::Instanced
    }

    fn params(&self) -> Vec<ParamDef> {
        vec![
            param("width", "Tunnel width", 0.5, 2.0, 1.0),
            param("crystal", "Crystal size", 0.5, 2.0, 1.0),
            param("punchamt", "Kick punch", 0.0, 2.0, 1.0),
            param("spinamt", "Crystal spin", 0.0, 3.0, 1.0),
            param("twistamt", "Twist", 0.0, 3.0, 1.0),
            param("roll", "Roll", 0.0, 2.0, 1.0),
        ]
    }

    fn set_params(&mut self, v: &[f32]) {
        if let [width, crystal, punch_amt, spin_amt, twist_amt, roll] = *v {
            self.width = width;
            self.crystal = crystal;
            self.punch_amt = punch_amt;
            self.spin_amt = spin_amt;
            self.twist_amt = twist_amt;
            self.roll = roll;
        }
    }

    fn build(&mut self) -> Vec<MeshData> {
        vec![crystal_mesh(), mesh::plane(1200.0, 1200.0)]
    }

    fn cut_in(&mut self) {
        self.history.fill(0.0);
        self.phase = 0.0;
        self.bloom = 0.0;
        self.drop_age = 16.0;
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        let phrase = rx.beat_s * TAU / 64.0;
        let swing = (phrase * 0.5).sin();
        let eye = [swing * 1.5, (phrase * 0.75).cos(), -8.0];
        let rot = euler(0.0, swing * 4.0, phrase.sin() * 7.0 * self.roll);
        out.cam = Cam { pos: eye, look: add(eye, m3_apply(&rot, [0.0, 0.0, 1.0])), fov: 56.0 };
        out.up = m3_apply(&rot, [0.0, 1.0, 0.0]);
        let clk = self.travel.step(rx.clk, 1.0);
        let travel = clk * 4.8;
        let spin = self.spin.step(rx.clk_high, self.spin_amt) * 0.46;
        self.phase += dt * 60.0;
        while self.phase >= 1.0 {
            self.head = (self.head + 1) % 96;
            self.history[self.head] = rx.kick * (1.0 - rx.calm);
            self.phase -= 1.0;
        }
        // Keep the original four-bar bloom but give the onset time to open.
        if rx.dropped {
            self.drop_age = 0.0;
        }
        self.drop_age = (self.drop_age + dt * rx.bpm.max(30.0) / 60.0).min(16.0);
        let target = smooth01(1.0 - self.drop_age / 16.0);
        self.bloom = super::rx::follow(self.bloom, target, 12.0, 12.0, dt);
        let twist = (0.012 + 0.01 * swing) * self.twist_amt;
        let radius = self.width * (1.0 + 0.9 * self.bloom) * (1.0 + 0.35 * (rx.mid_fast - 0.35));
        let swell = self.crystal * (1.0 + 0.3 * rx.bass_fast * (1.0 - rx.calm));
        for i in 0..600 {
            let z = (h(i, 1) * 240.0 - travel).rem_euclid(240.0) - 6.0;
            let a = i as f32 * 2.39996 + z * twist + phrase.sin() * 1.4 + clk * 0.04;
            let r = ((7.0 + h(i, 2) * 9.0) * radius).max(6.5);
            // Park fully collapsed instances at the fade boundary until
            // the wrap, keeping even the dormant origins clear of the eye.
            let pos = [a.cos() * r, a.sin() * r, z.max(1.0)];
            let delay = (z * 0.5).clamp(0.0, 70.0);
            let sample = |k: usize| self.history[(self.head + 96 - k) % 96];
            let k = delay as usize;
            let punch = sample(k) + (sample(k + 1) - sample(k)) * delay.fract();
            // Vanish before the eye, even at maximum size and punch.
            // Bound the longest tip, not just the crystal's origin.
            let size = (0.6 + 1.2 * h(i, 3)) * swell * (1.0 + 0.6 * self.punch_amt * punch);
            let fade = smooth01((z - 1.0) / 13.0) * smooth01((234.0 - z) / 34.0);
            let size = size.min(((z - eye[2] - 7.0) / 1.6).max(0.0)).min(0.38 * r) * fade;
            let turn = spin * (h(i, 4) * 2.0 - 1.0);
            let q = euler(turn * 60.0, a.to_degrees(), turn * 35.0 + 90.0);
            out.draws.push(Draw { xf: Xf::trs(pos, q, [size; 3]), ..Draw::at(0, pos, [h(i, 5), 0.0, 0.0, 0.0]) });
        }
        out.g[0] = [clk, rx.lum, rx.mid_fast, rx.high_fast];
        out.g[1] = [rx.bass_fast, rx.mh_fast, 0.35 + 0.5 * self.bloom + 0.2 * rx.lum, rx.beat_s];
        stage::haze(out, rx, pal, 0, []);
        out.draws.push(Draw { add: true, ..Draw::at(1, [0.0, 0.0, 300.0], [0.0, 1.0, 0.0, 0.0]) });

        // Re-evaluate z from its seed. Subtracting the near offset on
        // every update, as in Unity, made dust speed depend on frame rate.
        for i in 0..2048 {
            let a = h(i, 9) * TAU;
            let r = h(i, 10).sqrt() * 13.0;
            let z = (h(i, 11) * 240.0 - travel * 1.4).rem_euclid(240.0);
            let p: V3 = [a.cos() * r, a.sin() * r, z];
            let v = h(i, 12);
            let spark = smooth01((v - 0.8) * 5.0) * rx.high_fast;
            let power = (0.35 + 1.5 * spark) * (0.45 + 0.4 * rx.lum) * (-z * 0.014).exp() * smooth01(z / 8.0);
            out.glow(p, 0.15 * (0.6 + 0.8 * v) * (1.0 + spark), mesh::mul(pal.at(v * 0.9 + p[1] * 0.015), power));
        }
    }
}
