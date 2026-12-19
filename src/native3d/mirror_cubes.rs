//! mirror_cubes_3d: a cube tiled in mirrors, turning in a dark room under
//! two pin spots. Every tile the spots hit throws its own reflected beam
//! through the smoke, and a sparkle lands where it meets a wall or the
//! floor, so the room swims with light as the cube turns.
//!  - Shape: the tiles burst off their faces on the kick and fly apart on a
//!    drop, settling back into the cube; in breakdowns they drift apart
//!    into a slow cloud of mirrors and re-form when the beat returns.
//!  - Motion: the cube turns on the energy clock, its spin reversing with
//!    each 8-bar phrase; a burst tumbles each tile on its own axis.

use std::f32::consts::PI;

use super::lit::{self, Lit, Look, Spot, h, scale3, wrap};
use super::mesh::{self, MeshData, V3, add, dot, mul, norm, sub};
use super::rx::{Rx, follow};
use super::show::{Frame, Pal, Show};
use super::xf::{M3, Xf, angle_axis, euler, look_rotation, m3_apply, m3_mul};
use crate::showparams::ParamDef;

/// Tiles across a face.
const N: usize = 5;
const HALF: f32 = 1.25;
const ROOM: f32 = 11.0;
const FLOOR_Y: f32 = -3.6;
const CEIL_Y: f32 = 9.0;
const CENTRE: V3 = [0.0, 1.4, 1.0];

const M_FLOOR: usize = 0;
const M_WALL: usize = 1;
const M_SIDE: usize = 2;
const M_TILE: usize = 3;
const M_GLOW: usize = 4;
const M_CONE: usize = 5;

const LOOK: Look = Look { classic_a: [1.0, 0.95, 0.9], classic_b: [0.5, 0.6, 1.0], spots: [0.05, 0.55, 0.2] };

struct Tile {
    /// Where it sits on the cube and the way its face looks (cube space).
    at: V3,
    face: M3,
    /// A slight tilt, so neighbours throw their light apart.
    tilt: M3,
    /// Its burst: how far, which way off the face, the axis it tumbles on.
    far: f32,
    drift: V3,
    spin_axis: V3,
}

pub struct MirrorCubes {
    lit: Lit,
    tiles: Vec<Tile>,
    yaw: f32,
    pitch: f32,
    last_travel: Option<f32>,
    burst: f32,
    /// Breakdown tumble (degrees): winds up while calm, unwinds after.
    drift: f32,
}

impl Default for MirrorCubes {
    fn default() -> Self {
        Self { lit: Lit::default(), tiles: Vec::new(), yaw: 20.0, pitch: 15.0, last_travel: None, burst: 0.0, drift: 0.0 }
    }
}

/// Where a ray from `p` along `d` meets the room, and that surface's normal.
fn hit_room(p: V3, d: V3) -> Option<(f32, V3)> {
    let mut best: Option<(f32, V3)> = None;
    let mut test = |t: f32, n: V3| {
        if t > 0.05 && best.is_none_or(|(b, _)| t < b) {
            best = Some((t, n));
        }
    };
    if d[1] < -1e-4 {
        test((FLOOR_Y - p[1]) / d[1], [0.0, 1.0, 0.0]);
    }
    if d[1] > 1e-4 {
        test((CEIL_Y - p[1]) / d[1], [0.0, -1.0, 0.0]);
    }
    if d[0] > 1e-4 {
        test((ROOM - p[0]) / d[0], [-1.0, 0.0, 0.0]);
    }
    if d[0] < -1e-4 {
        test((-ROOM - p[0]) / d[0], [1.0, 0.0, 0.0]);
    }
    if d[2] > 1e-4 {
        test((ROOM - p[2]) / d[2], [0.0, 0.0, -1.0]);
    }
    if d[2] < -1e-4 {
        test((-ROOM - p[2]) / d[2], [0.0, 0.0, 1.0]);
    }
    best
}

fn reflect(i: V3, n: V3) -> V3 {
    sub(i, mul(n, 2.0 * dot(i, n)))
}

impl Show for MirrorCubes {
    fn shader(&self) -> &'static str {
        lit::SHADER
    }

    fn build(&mut self) -> Vec<MeshData> {
        let step = 2.0 * HALF / N as f32;
        let faces: [(V3, V3); 6] = [
            ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
            ([-1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
            ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
            ([0.0, -1.0, 0.0], [0.0, 0.0, 1.0]),
            ([0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
            ([0.0, 0.0, -1.0], [0.0, 1.0, 0.0]),
        ];
        self.tiles.clear();
        let mut n = 0;
        for (f, up) in faces {
            let face = look_rotation(f, up);
            for j in 0..N {
                for i in 0..N {
                    let u = -HALF + step * (i as f32 + 0.5);
                    let v = -HALF + step * (j as f32 + 0.5);
                    let at = add(mul(f, HALF), m3_apply(&face, [u, v, 0.0]));
                    let ax = norm([h(n, 1) - 0.5, h(n, 2) - 0.5, 0.0]);
                    let tilt = angle_axis(1.5 + 3.0 * h(n, 3), ax);
                    let drift = norm([h(n, 4) - 0.5, h(n, 5) - 0.5, h(n, 6) - 0.5]);
                    let spin_axis = norm([h(n, 7) - 0.5, h(n, 8) - 0.5, h(n, 9) - 0.5]);
                    self.tiles.push(Tile { at, face, tilt, far: 0.4 + 0.9 * h(n, 10), drift, spin_axis });
                    n += 1;
                }
            }
        }
        let t = step * 0.92;
        let m = vec![
            mesh::rounded_box([2.0 * ROOM, 0.2, 2.0 * ROOM], 0.0, 1),
            mesh::rounded_box([2.0 * ROOM, CEIL_Y - FLOOR_Y, 0.3], 0.0, 1),
            mesh::rounded_box([0.3, CEIL_Y - FLOOR_Y, 2.0 * ROOM], 0.0, 1),
            mesh::rounded_box([t, t, 0.06], 0.012, 1),
            mesh::plane(1.0, 1.0),
            mesh::cone(24),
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
        let gain = rx.gain(0.75, 1.3) * self.lit.knobs.glow;
        let travel = self.lit.travel;
        let mut dtr = self.last_travel.map_or(0.0, |l| travel - l);
        if dtr < 0.0 {
            dtr += 4096.0;
        }
        self.last_travel = Some(travel);
        let swing = (b / 32.0 * PI).sin();
        self.yaw = (self.yaw + dtr * 16.0 * swing) % 360.0;
        self.pitch = (self.pitch + dtr * 5.0 * (b / 48.0 * PI).cos()) % 360.0;
        let rot = euler(self.pitch, self.yaw, 0.0);

        // The burst: a kick pops the tiles off, a drop throws them, a
        // breakdown lets them drift; tension pulls them in tight.
        let want = (0.16 * rx.kick + 0.08 * rx.bass_fast) * (1.0 - calm) + 2.0 * rx.impact + 1.4 * calm;
        let want = want * (1.0 - 0.6 * rx.tension);
        self.burst = follow(self.burst, want, 12.0, 2.2, dt);
        let ex = self.burst;
        self.drift = (self.drift + dt * calm * 30.0) * (-(dt * (1.0 - calm) * 1.2)).exp();
        let cast = self.lit.knobs.cast;

        Lit::draw(out, M_FLOOR, Xf::t([0.0, FLOOR_Y - 0.1, 0.0]), lit::BLACK);
        Lit::draw(out, M_WALL, Xf::t([0.0, (CEIL_Y + FLOOR_Y) / 2.0, ROOM + 0.15]), lit::PANEL);
        Lit::draw(out, M_SIDE, Xf::t([ROOM + 0.15, (CEIL_Y + FLOOR_Y) / 2.0, 0.0]), lit::PANEL);
        Lit::draw(out, M_SIDE, Xf::t([-ROOM - 0.15, (CEIL_Y + FLOOR_Y) / 2.0, 0.0]), lit::PANEL);

        // Two pin spots on the cube: a warm white key high left, the
        // palette's colour low right.
        let swing_k = (b / 64.0 * PI).sin() * 1.5;
        let keys: [(V3, [f32; 3]); 2] = [
            ([-4.5 + swing_k, 7.5, -4.5], lit::mix3(self.lit.col_a, [1.0, 0.97, 0.92], 0.6)),
            ([5.0, -1.0 + swing_k * 0.5, -5.5], self.lit.col_b),
        ];
        let level = gain * (0.8 + 0.4 * rx.energy + 0.8 * rx.impact) * (1.0 - 0.35 * calm);
        for (k, &(kp, kc)) in keys.iter().enumerate() {
            let dir = norm(sub(CENTRE, kp));
            let dist = mesh::len(sub(CENTRE, kp));
            let half = ((HALF * 1.9 + ex * 0.8) / dist).atan().to_degrees();
            let s = Spot {
                pos: kp,
                dir,
                half,
                gobo: 0.0,
                gobo_b: 0.0,
                blend: 0.0,
                rot: 0.0,
                col: scale3(kc, level * if k == 0 { 1.2 } else { 0.8 }),
            };
            Lit::beam(out, M_CONE, &s, dist + 2.0);
            // As a light on the mirrors: a small hard source makes glints.
            self.lit.light(kp, kp, scale3(kc, level * 40.0 * if k == 0 { 1.0 } else { 0.7 }), 0.08);
        }

        for t in self.tiles.iter() {
            let fly = ex * t.far;
            let local = add(add(t.at, mul(m3_apply(&t.face, [0.0, 0.0, 1.0]), fly * 0.9)), mul(t.drift, fly * 0.6));
            let pos = add(CENTRE, m3_apply(&rot, local));
            let tumble = angle_axis(fly * 70.0 + self.drift * t.far, t.spin_axis);
            let r = m3_mul(&rot, &m3_mul(&tumble, &m3_mul(&t.face, &t.tilt)));
            let nrm = norm([r[0][2], r[1][2], r[2][2]]);
            // What the tile shows the eye: each key's light, if its mirror
            // angle sends it here (a soft lobe, so a tile flashes as it turns).
            let eye = norm(sub(out.cam.pos, pos));
            let mut glint = [0.0f32; 3];
            for &(kp, kc) in keys.iter() {
                let inc = norm(sub(pos, kp));
                let rd = reflect(inc, nrm);
                let a = dot(rd, eye).max(0.0);
                let g = a.powf(60.0) * 6.0 + a.powf(8.0) * 0.25;
                glint = lit::mix3(glint, add(glint, scale3(kc, g * level)), 1.0);
            }
            Lit::draw_emit(out, M_TILE, Xf::tr(pos, r), lit::MIRROR, [glint[0], glint[1], glint[2], 1.0]);
            for (k, &(kp, kc)) in keys.iter().enumerate() {
                let inc = norm(sub(pos, kp));
                if dot(inc, nrm) >= -0.05 {
                    continue;
                }
                let rd = reflect(inc, nrm);
                let Some((dist, pn)) = hit_room(pos, rd) else { continue };
                let hit = add(pos, mul(rd, dist));
                let strength = level * (-dot(inc, nrm)).powf(0.5) * if k == 0 { 1.0 } else { 0.6 };
                let size = 0.18 + dist * 0.03;
                let c = scale3(kc, strength * 2.2 / (1.0 + dist * 0.04));
                let at = add(hit, mul(pn, 0.03));
                let face = look_rotation(mul(pn, -1.0), if pn[1].abs() > 0.5 { [0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0] });
                Lit::draw_add(out, M_GLOW, Xf::trs(at, face, [size, size, 1.0]), lit::GLOW, [c[0], c[1], c[2], 1.0]);
                let ray = Spot {
                    pos,
                    dir: rd,
                    half: 0.5 + 0.4 * ex.min(1.0),
                    gobo: 0.0,
                    gobo_b: 0.0,
                    blend: 0.0,
                    rot: 0.0,
                    col: scale3(kc, strength * 0.12 * cast),
                };
                Lit::beam(out, M_CONE, &ray, dist);
            }
        }
        // A faint top light so the room has edges.
        self.lit.light([-6.0, CEIL_Y - 0.5, 0.0], [6.0, CEIL_Y - 0.5, 0.0], scale3([0.4, 0.45, 0.55], 0.25 + 0.3 * calm), 0.5);
        self.lit.finish(out, rx, pal, 50.0, 0.004, 0.045, 1.0);

        let sb = self.lit.shot(b);
        let th = (travel * 0.9).to_radians();
        let (rad, y, look): (f32, f32, V3) = match wrap(sb, 3) {
            1 => (6.0, 0.2, CENTRE),
            2 => (8.5, 3.8, [0.0, 0.8, 1.0]),
            _ => (7.5, 1.8, CENTRE),
        };
        let pos = [CENTRE[0] + th.sin() * rad * 0.6, y, CENTRE[2] - (th.cos() * 0.2 + 0.8) * rad];
        self.lit.camera(out, pos, look, dt, 1.8, 50.0);
    }
}
