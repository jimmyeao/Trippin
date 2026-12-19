//! Printed GearKit parts use dm throughout. The plate drawings use mm
//! from the near left corner, with the image's first row at the back.
use super::mesh::{self, MeshData, V3, Vertex, mul};
use super::show::{Draw, Frame};
use super::xf::{Xf, euler};

pub fn panel(origin: V3, x: f32, z: f32, y: f32) -> V3 {
    mesh::add(origin, [x * 0.01, y * 0.01, z * 0.01])
}

// GearKit repeats a profile point at a crease. Sharing the other rings
// gives the domed knobs and the record lip smooth highlights.
pub fn lathe(profile: &[[f32; 2]], sides: usize, band: bool) -> MeshData {
    let mut m = MeshData::default();
    let r = profile.iter().map(|p| p[0]).fold(0.0, f32::max);
    let lo = profile.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min);
    let hi = profile.iter().map(|p| p[1]).fold(f32::NEG_INFINITY, f32::max);
    let w = (sides + 1) as u32;
    for (i, &[radius, y]) in profile.iter().enumerate() {
        let a = profile[i.saturating_sub(1)];
        let b = profile[(i + 1).min(profile.len() - 1)];
        for j in 0..=sides {
            let u = j as f32 / sides as f32;
            let (s, c) = (u * std::f32::consts::TAU).sin_cos();
            let pos = [radius * c, y, radius * s];
            let n = mesh::norm([(a[1] - b[1]) * c, b[0] - a[0], (a[1] - b[1]) * s]);
            let uv = if band {
                [u, (y - lo) / (hi - lo).max(1e-6)]
            } else {
                [0.5 + pos[0] / (2.0 * r), 0.5 + pos[2] / (2.0 * r)]
            };
            let k = m.verts.len() as u32;
            m.verts.push(Vertex { pos, n, uv });
            if j < sides && profile[i] != b {
                m.idx.extend([k, k + 1, k + w + 1, k, k + w + 1, k + w]);
            }
        }
    }
    m.orient()
}

pub fn knob(r: f32, h: f32) -> MeshData {
    let lip = [r * 0.88, h - r * 0.14];
    let shoulder = [r * 0.9, h * 0.35];
    lathe(
        &[
            [0.0, h],
            [r * 0.55, h - r * 0.04],
            [r * 0.82, h - r * 0.08],
            lip,
            lip,
            shoulder,
            shoulder,
            [r, h * 0.3],
            [r, 0.0],
            [r, 0.0],
            [0.0, 0.0],
        ],
        40,
        false,
    )
}

#[derive(Clone, Copy)]
pub struct Finish(pub V3, pub f32, pub f32, pub f32);
pub const ALU: Finish = Finish([0.78, 0.79, 0.81], 1.0, 0.30, 0.7);
pub const DARK: Finish = Finish([0.42, 0.43, 0.45], 1.0, 0.38, 0.6);
pub const CHROME: Finish = Finish([0.92, 0.92, 0.94], 1.0, 0.08, 0.0);
pub const RUBBER: Finish = Finish([0.016, 0.016, 0.017], 0.0, 0.85, 0.0);
pub const CAP: Finish = Finish([0.03, 0.03, 0.032], 0.0, 0.45, 0.0);
pub const LINE: Finish = Finish([0.8; 3], 0.0, 0.5, 0.0);
pub const GLOSS: Finish = Finish([0.02, 0.02, 0.022], 0.0, 0.18, 0.0);
pub const BLACK: Finish = Finish([0.022, 0.022, 0.024], 0.0, 0.5, 0.0);
pub const SILVER: Finish = Finish([0.6, 0.6, 0.62], 0.7, 0.32, 0.0);

#[derive(Default, Clone, Copy)]
pub struct Part(usize);
impl Part {
    pub fn new(meshes: &mut Vec<MeshData>, mesh: MeshData) -> Self {
        let slot = meshes.len();
        meshes.push(mesh);
        Self(slot)
    }
    // p.x selects the HqGear mode. All overrides live in the instance
    // stream, including two different records sharing the same mesh.
    pub fn mode(self, out: &mut Frame, xf: Xf, p: [f32; 4], e: [f32; 4]) {
        out.draws.push(Draw { mesh: self.0, xf, p, e, add: false });
    }
    pub fn print(self, out: &mut Frame, xf: Xf, mat: Finish, slot: f32) {
        let Finish([r, g, b], metal, rough, aniso) = mat;
        self.mode(out, xf, [0.0, metal, rough, slot], [r, g, b, aniso]);
    }
    pub fn draw(self, out: &mut Frame, xf: Xf, mat: Finish) {
        self.print(out, xf, mat, 0.0);
    }
    pub fn at(self, out: &mut Frame, p: V3, mat: Finish) {
        self.draw(out, Xf::t(p), mat);
    }
    pub fn led(self, out: &mut Frame, xf: Xf, c: V3, level: f32) {
        self.button(out, xf, [0.03; 3], 0.3, c, level);
    }
    // A tinted cap stays its own colour even when its lamp goes out.
    pub fn button(self, out: &mut Frame, xf: Xf, tint: V3, rough: f32, c: V3, level: f32) {
        let [r, g, b] = mul(c, level);
        self.mode(out, xf, [9.0, tint[0], tint[1], tint[2]], [r, g, b, rough]);
    }
    pub fn knurl(self, out: &mut Frame, xf: Xf, mat: Finish, radius: f32) {
        let Finish([r, g, b], metal, rough, _) = mat;
        self.mode(out, xf, [3.0, metal, rough, radius], [r, g, b, 0.0]);
    }
    pub fn dial(self, out: &mut Frame, p: V3, mat: Finish, radius: f32, val: f32) {
        self.knurl(out, Xf::tr(p, euler(0.0, 135.0 * val.clamp(-1.0, 1.0), 0.0)), mat, radius);
    }
}
