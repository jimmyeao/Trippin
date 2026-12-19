//! Untextured GearKit. The three installation scripts specify dimensions
//! in metres. Convert the entire rig to 10 cm gear units together, so
//! light ranges, winch travel, camera clearance and fog agree.

use super::lit::smooth01;
use super::mesh::{self, MeshData, V3, Vertex, add, mul, sub};
use super::rx::Rx;
use super::show::{Draw, Frame, Pal};
use super::stage;
use super::xf::Xf;

#[derive(Clone, Copy)]
pub struct Material(pub V3, pub f32, pub f32); // tint, metal, roughness

impl Material {
    pub fn draw(self, out: &mut Frame, mesh: usize, xf: Xf, emit: V3) {
        let [r, g, b] = self.0;
        out.draws.push(Draw { mesh, xf, add: false, p: [r, g, b, self.2], e: [emit[0], emit[1], emit[2], self.1] });
    }
}

/// Four local lights and the three broad lobes reflected by polished
/// hardware. g[3..12] belongs to stage::env.
pub fn lights(out: &mut Frame, lamps: [([f32; 4], V3); 4], sky: V3, a: V3, b: V3, angle: f32) {
    for (i, (pos, [r, g, b])) in lamps.into_iter().enumerate() {
        out.g[12 + i] = pos.map(|v| v * 10.0);
        out.g[16 + i] = [r, g, b, 0.0];
    }
    out.g[20] = [sky[0], sky[1], sky[2], 0.0];
    out.g[21] = [a[0], a[1], a[2], angle];
    out.g[22] = [b[0], b[1], b[2], -angle];
}

pub fn finish(out: &mut Frame, rx: &Rx, pal: &Pal, haze_mesh: usize, density: f32) {
    // Reflect the practical fixtures, not the air. Keep the far fade
    // inside the shared ground quad even in decimetres.
    out.mirror_floor(0.0, 350.0, 0.38);
    stage::env(out, rx, pal, haze_mesh, density);
    for d in &mut out.draws {
        d.xf.t = mul(d.xf.t, 10.0);
        for row in &mut d.xf.m {
            *row = mul(*row, 10.0);
        }
    }
    for beam in &mut out.beams {
        for v in &mut beam.start {
            *v *= 10.0;
        }
        for v in &mut beam.end[..3] {
            *v *= 10.0;
        }
    }
    out.cam.pos = mul(out.cam.pos, 10.0);
    out.cam.look = mul(out.cam.look, 10.0);
}

/// Store a start pose only at a change. A moving target keeps travelling
/// while the previous figure hands over.
#[derive(Default)]
pub struct Cycle {
    last: Option<usize>,
    start: f32,
}

impl Cycle {
    pub fn step(&mut self, beat: f32, order: &[usize]) -> (usize, bool, f32) {
        let k = (beat / 16.0).floor().rem_euclid(order.len() as f32) as usize % order.len();
        let form = order[k];
        let changed = self.last != Some(form);
        if changed {
            self.start = if self.last.is_none() { beat - 1.0 } else { beat };
            self.last = Some(form);
        }
        (form, changed, smooth01(beat - self.start))
    }
}

#[derive(Default)]
pub struct Rings([(f32, f32); 4]);

impl Rings {
    pub fn step(&mut self, rx: &Rx, dt: f32, base: f32, amount: f32) {
        if rx.kick_onset && rx.calm < 0.5 {
            self.0.rotate_right(1);
            self.0[0] = (0.0, base);
        }
        if self.0[0].0 < 0.1 && self.0[0].1 > 0.0 {
            self.0[0].1 = self.0[0].1.max(base + amount * rx.kick);
        }
        for (age, _) in &mut self.0 {
            *age = (*age + dt).min(4.0);
        }
    }

    pub fn at(&self, r: f32, speed: f32, width: f32, decay: f32) -> f32 {
        self.0
            .iter()
            .map(|&(age, amp)| {
                let d = r - age * speed;
                amp * (-d * d * width - age * decay).exp() * smooth01(age / 0.13)
            })
            .sum()
    }
}

/// Split the profile at each segment so the cap and rim meet at a
/// sharp edge. Each profile runs from the top centre down the outside.
pub fn lathe(profile: &[[f32; 2]], sides: usize) -> MeshData {
    let mut mesh = MeshData::default();
    for pair in profile.windows(2) {
        let dr = pair[1][0] - pair[0][0];
        let dy = pair[1][1] - pair[0][1];
        for j in 0..=sides {
            let (s, c) = (j as f32 * std::f32::consts::TAU / sides as f32).sin_cos();
            let n = mesh::norm([-dy * c, dr, -dy * s]);
            let i = mesh.verts.len() as u32;
            for &[r, y] in pair {
                mesh.verts.push(Vertex { pos: [r * c, y, r * s], n, uv: [0.0; 2] });
            }
            if j < sides {
                mesh.idx.extend([i, i + 1, i + 2, i + 2, i + 1, i + 3]);
            }
        }
    }
    mesh.orient()
}

pub fn truss(length: f32, width: f32) -> MeshData {
    let h = width * 0.5;
    let corners = [[0.0, -h, -h], [0.0, h, -h], [0.0, h, h], [0.0, -h, h]];
    let bays = (length / width).round().max(1.0) as usize;
    let mut parts = Vec::new();
    for j in 0..4 {
        let a = corners[j];
        let b = corners[(j + 1) % 4];
        let end = [length * 0.5, 0.0, 0.0];
        parts.push(mesh::tube(&[sub(a, end), add(a, end)], &[0.024; 2], 8));
        for i in 0..bays {
            let at =
                |k: usize| add(if k % 2 == 0 { a } else { b }, [length * (k as f32 / bays as f32 - 0.5), 0.0, 0.0]);
            parts.push(mesh::tube(&[at(i), at(i + 1)], &[0.011; 2], 5));
        }
    }
    MeshData::combine(parts)
}
