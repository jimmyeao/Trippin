//! mirror_cubes_3d: a big cube tiled in small silver mirrors, turning in
//! front of a bright backlight whose rays stream out past its edges
//! through haze. The tiles reflect a mottled studio and catch two key
//! lights, so they glitter as the cube turns.
//!  - Shape: the tiles burst off their faces on the kick and fly apart on a
//!    drop, settling back into the cube; in breakdowns they drift apart
//!    into a slow cloud of mirrors and re-form when the beat returns.
//!  - Motion: the cube turns on the energy clock, its spin reversing with
//!    each 8-bar phrase; the rays turn with it; a burst tumbles each tile.

use std::f32::consts::PI;

use super::lit::{self, Lit, Look, Spot, h, scale3, wrap};
use super::mesh::{self, MeshData, V3, add, dot, mul, norm, sub};
use super::rx::{Rx, follow, repeat};
use super::show::{Frame, Pal, Show};
use super::xf::{M3, Xf, angle_axis, euler, look_rotation, m3_apply, m3_mul};
use crate::showparams::ParamDef;

/// Tiles across a face.
const N: usize = 11;
const HALF: f32 = 1.5;
const CENTRE: V3 = [0.0, 1.4, 1.0];

const M_TILE: usize = 0;
const M_GLOW: usize = 1;
const M_CONE: usize = 2;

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
    /// The backlight's rays' turn, degrees.
    rays: f32,
}

impl Default for MirrorCubes {
    fn default() -> Self {
        Self { lit: Lit::default(), tiles: Vec::new(), yaw: 20.0, pitch: 15.0, last_travel: None, burst: 0.0, drift: 0.0, rays: 0.0 }
    }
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
        let t = step * 0.95;
        let m = vec![
            mesh::rounded_box([t, t, 0.025], 0.006, 1),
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
        let want = (0.1 * rx.kick + 0.05 * rx.bass_fast) * (1.0 - calm) + 1.2 * rx.impact + 0.9 * calm;
        let want = want * (1.0 - 0.6 * rx.tension);
        self.burst = follow(self.burst, want, 12.0, 2.2, dt);
        let ex = self.burst;
        self.drift = (self.drift + dt * calm * 30.0) * (-(dt * (1.0 - calm) * 1.2)).exp();

        // The camera first: the backlight sits behind the cube from it.
        let sb = self.lit.shot(b);
        let th = (travel * 0.9).to_radians();
        let (rad, y, look): (f32, f32, V3) = match wrap(sb, 3) {
            1 => (5.0, CENTRE[1] - 1.2, CENTRE),
            2 => (6.4, CENTRE[1] + 2.4, CENTRE),
            _ => (5.6, CENTRE[1] + 0.4, CENTRE),
        };
        let want = [CENTRE[0] + th.sin() * rad * 0.5, y, CENTRE[2] - (th.cos() * 0.15 + 0.85) * rad];
        self.lit.camera(out, want, look, dt, 1.8, 48.0);
        let cam = out.cam.pos;
        let vd = norm(sub(CENTRE, cam));
        let right = norm(mesh::cross([0.0, 1.0, 0.0], vd));
        let up = mesh::cross(vd, right);

        let level = gain * (0.8 + 0.4 * rx.energy + 0.8 * rx.impact) * (1.0 - 0.3 * calm);
        // Two keys for the tiles' glints: a warm white high left, the
        // palette's colour low right.
        let swing_k = (b / 64.0 * PI).sin() * 1.5;
        let keys: [(V3, [f32; 3]); 2] = [
            (add(cam, [-4.0 + swing_k, 5.0, 1.0]), lit::mix3(self.lit.col_a, [1.0, 0.97, 0.92], 0.6)),
            (add(cam, [4.5, -2.0 + swing_k * 0.5, 0.5]), self.lit.col_b),
        ];
        for &(kp, kc) in keys.iter() {
            self.lit.light(kp, kp, scale3(kc, level * 30.0), 0.08);
        }

        // The backlight: a big soft halo behind the cube and rays streaming
        // out past its edges (the cube hides them where it stands in front).
        let bl = add(CENTRE, mul(vd, 2.4));
        let tint = lit::mix3([1.0, 1.0, 1.0], self.lit.col_a, 0.15);
        let face = look_rotation(vd, [0.0, 1.0, 0.0]);
        let hs = 13.0 + 3.0 * ex.min(1.5);
        let hl = level * (0.55 + 0.35 * rx.kick);
        Lit::draw_add(out, M_GLOW, Xf::trs(bl, face, [hs, hs, 1.0]), lit::GLOW, [tint[0] * hl, tint[1] * hl, tint[2] * hl, 0.0]);
        self.rays = repeat(self.rays + dtr * 2.5 * swing, 360.0);
        const RAYS: usize = 18;
        for i in 0..RAYS {
            let a = (self.rays + 360.0 * i as f32 / RAYS as f32 + 7.0 * (i as f32 * 2.3).sin()).to_radians();
            let radial = add(mul(right, a.cos()), mul(up, a.sin()));
            let dir = norm(sub(radial, mul(vd, 0.5)));
            let flick = 0.55 + 0.45 * (b * 0.37 + i as f32 * 1.7).sin() * (b * 0.23 + i as f32 * 0.9).cos();
            let ray = Spot {
                pos: bl,
                dir,
                half: 3.0 + 2.5 * h(i as i32, 31),
                gobo: 0.0,
                gobo_b: 0.0,
                blend: 0.0,
                rot: 0.0,
                col: scale3(tint, level * flick * (0.9 + 0.8 * ex.min(1.5))),
            };
            Lit::beam(out, M_CONE, &ray, 16.0);
        }
        out.g[10] = [0.35, 1.2 * gain * (0.85 + 0.3 * rx.energy), 0.0, 0.0];

        for t in self.tiles.iter() {
            let fly = ex * t.far;
            let local = add(add(t.at, mul(m3_apply(&t.face, [0.0, 0.0, 1.0]), fly * 0.9)), mul(t.drift, fly * 0.6));
            let pos = add(CENTRE, m3_apply(&rot, local));
            let tumble = angle_axis(fly * 70.0 + self.drift * t.far, t.spin_axis);
            let r = m3_mul(&rot, &m3_mul(&tumble, &m3_mul(&t.face, &t.tilt)));
            let nrm = norm([r[0][2], r[1][2], r[2][2]]);
            // What the tile shows the eye: each key's light, if its mirror
            // angle sends it here (a soft lobe, so a tile flashes as it turns).
            let eye = norm(sub(cam, pos));
            let mut glint = [0.0f32; 3];
            for &(kp, kc) in keys.iter() {
                let inc = norm(sub(pos, kp));
                let rd = reflect(inc, nrm);
                let a = dot(rd, eye).max(0.0);
                let g = a.powf(60.0) * 5.0 + a.powf(8.0) * 0.2;
                glint = add(glint, scale3(kc, g * level));
            }
            Lit::draw_emit(out, M_TILE, Xf::tr(pos, r), lit::MIRROR, [glint[0], glint[1], glint[2], 1.0]);
        }
        self.lit.finish(out, rx, pal, 50.0, 0.004, 0.03, 1.0);
    }
}
