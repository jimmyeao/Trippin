//! The club shares DjBot's show and stage. Only its audience needs the
//! Alice meshes (tools/crowd_meshes.py --out Robots --loose).
use super::lit::h;
use super::mesh::{MeshData, Vertex};
use super::robot::PartPool;
use super::show::Draw;
use super::xf::{Xf, euler};
use std::f32::consts::TAU;

const DESIGNS: [&[u8]; 6] = [
    include_bytes!("../../assets/native3d/robots/r1_ceramic.bytes"),
    include_bytes!("../../assets/native3d/robots/r1_chrome.bytes"),
    include_bytes!("../../assets/native3d/robots/r1_deco.bytes"),
    include_bytes!("../../assets/native3d/robots/r1_mech.bytes"),
    include_bytes!("../../assets/native3d/robots/r1_neon.bytes"),
    include_bytes!("../../assets/native3d/robots/r1_tin.bytes"),
];

/// StageDirector.LoadCrowdMesh. Reflect X and reverse each triangle together.
/// The two unused UVs carry RG and BA as exactly representable integers.
fn decode(data: &[u8]) -> Option<MeshData> {
    let header = data.strip_prefix(b"TCRW")?;
    let nv = u32::from_le_bytes(header.get(..4)?.try_into().ok()?) as usize;
    let ni = u32::from_le_bytes(header.get(4..8)?.try_into().ok()?) as usize;
    if nv == 0 || nv > 65536 || ni == 0 || ni % 3 != 0 {
        return None;
    }
    let body = header.get(8..)?;
    let vertices = body.get(..nv * 28)?;
    let indices = body.get(nv * 28..)?;
    if indices.len() != ni.checked_mul(2)? {
        return None;
    }
    let mut mesh = MeshData::default();
    for v in vertices.chunks_exact(28) {
        let read = |k: usize| f32::from_le_bytes(v[k..k + 4].try_into().unwrap());
        let pos = [-read(0), read(4), read(8)];
        let n = [-read(12), read(16), read(20)];
        if !pos.into_iter().chain(n).all(f32::is_finite) {
            return None;
        }
        let uv = [u16::from_le_bytes([v[24], v[25]]) as f32, u16::from_le_bytes([v[26], v[27]]) as f32];
        mesh.verts.push(Vertex { pos, n, uv });
    }
    for tri in indices.chunks_exact(6) {
        for k in [0, 4, 2] {
            let index = u16::from_le_bytes([tri[k], tri[k + 1]]);
            if index as usize >= nv {
                return None;
            }
            mesh.idx.push(index as u32);
        }
    }
    Some(mesh)
}

// These four shells have a narrow neck above y=.85. The Mech and Tin
// models carry shoulder hardware up past the jaw, so keep them whole.
const HELMETS: [usize; 4] = [0, 1, 2, 4];

fn helmet(source: &MeshData) -> MeshData {
    let mut head = MeshData::default();
    let mut remap = vec![u32::MAX; source.verts.len()];
    for tri in source.idx.chunks_exact(3) {
        if tri.iter().all(|&i| source.verts[i as usize].pos[1] < 0.85) {
            continue;
        }
        for &index in tri {
            let i = index as usize;
            if remap[i] == u32::MAX {
                let mut v = source.verts[i];
                // Tuck the cut ends inside the chrome collar so the
                // moving head doesn't carry bits of the back plate.
                if v.pos[1] < 0.85 {
                    v.pos = [v.pos[0] * 0.25, 0.84, v.pos[2] * 0.25];
                }
                v.pos[1] -= 0.92;
                remap[i] = head.verts.len() as u32;
                head.verts.push(v);
            }
            head.idx.push(remap[i]);
        }
    }
    head
}

#[derive(Default)]
pub(super) struct Crowd {
    first: usize,
    bodies: usize,
}
impl Crowd {
    pub fn build(&mut self, m: &mut Vec<MeshData>) {
        self.first = m.len();
        m.push(super::mesh::sphere(0.5, 12, 8));
        m.push(super::gear::lathe(&[[0., 0.5], [0.5, 0.5], [0.5, -0.5], [0., -0.5]], 8));
        m.push(super::mesh::rounded_box([1.; 3], 0.22, 2));
        self.bodies = m.len();
        m.extend(DESIGNS.iter().map(|d| decode(d).expect("invalid embedded TCRW robot")));
        for design in HELMETS {
            let shell = helmet(&m[self.bodies + design]);
            m.push(shell);
        }
    }

    pub fn draw(&self, r: &mut PartPool<'_>) {
        use super::lit::smooth01;
        use super::mesh::{add, lerp3, mul};
        use super::robot::{Android, AndroidPose};
        // Stagger the second rank so its hands appear between heads.
        for j in 0..45 {
            let row = j / 15;
            let x = ((j % 15) as f32 - 7. + 0.5 * (row % 2) as f32) * 2.04 + (h(j, 11) - 0.5) * 0.5;
            let z = 4.2 + row as f32 * 2.42 + (h(j, 12) - 0.5) * 0.55;
            let height = 3.48 + 0.40 * h(j, 13) - 0.09 * row as f32;
            let seed = h(j, 16);
            let style = (h(j, 15) * 7.) as i32;
            let b = r.b + (h(j, 21) * 16.).floor() * 0.5;
            let beat = (b * TAU).cos();
            let sway = (b * TAU / 4.).sin();
            let wave = (b * TAU / 8.).sin();
            let live = 1. - r.rx.calm;
            let bounce = (0.5 - 0.5 * beat) * (0.045 + 0.05 * seed) * live;
            let hips = [x + height * (0.025 + 0.03 * seed) * sway, height * (0.413 + bounce + 0.025 * r.rx.calm), z];
            // Different thresholds let an excited pocket rise before
            // its neighbours. Keep some heads visible even at the drop.
            let peak = smooth01((r.rx.lum - 0.52 - 0.29 * seed) / 0.22);
            let raised = smooth01((r.rx.impact - 0.18 * seed) * 1.85).max(peak);
            let lift = if style == 0 { 0.22 * raised } else { raised.max(r.rx.calm * (0.6 + 0.4 * seed)) };
            let film = style == 6 && j % 2 == 0;
            let mut hands = [[0.; 3]; 2];
            for (i, s) in [-1., 1.].into_iter().enumerate() {
                let pump = (0.5 + 0.5 * (r.b * TAU * 0.5).cos()).powi(3);
                let swing = (b * TAU * 0.5).sin() * s;
                let free = match style {
                    1 | 2 if (i == 0) == (style == 1) => [s * 0.19, 0.24 + 0.31 * pump, -0.05 + 0.16 * (1. - pump)],
                    3 => [s * (0.16 + 0.055 * sway), 0.32 + 0.14 * swing, 0.11],
                    4 => [s * (0.11 + 0.09 * swing), 0.24 + 0.07 * beat, 0.18],
                    5 => [s * 0.23 + 0.095 * wave, 0.39 + 0.085 * sway, 0.09],
                    _ => [s * 0.185, 0.095 + 0.055 * swing, 0.15],
                };
                let high = [s * (0.18 + 0.04 * seed) + 0.10 * wave, 0.53 + 0.035 * swing, 0.05 + 0.045 * sway];
                let hand = if film && i == 0 { [-0.16 + 0.025 * wave, 0.465, 0.12] } else { lerp3(free, high, lift) };
                hands[i] = add(hips, mul(hand, height));
            }
            let feet = [-1., 1.].map(|s| [x + s * 0.085 * height, 0.05 * height, z]);
            let pose = AndroidPose {
                pelvis: hips,
                yaw: 180. - x * 0.9 + 9. * wave,
                chest: [5. + 4. * beat * live, 10. * sway, 6. * wave],
                head: [-8. + 5. * beat * live, 12. * wave, 4. * sway],
                feet,
                hands,
                eye: 0.,
                core: 0.,
            };
            let shell = self.bodies + DESIGNS.len() + (h(j, 23) * HELMETS.len() as f32) as usize;
            Android { height, phones: false }.audience(r, pose, self.first, shell, seed, film);
        }
        // Three pairs of interleaved ranks. The narrowing pitch and
        // perspective compress the far crowd into a single dance floor.
        for j in 0..117 {
            let row = 2 * (j / 39) + if j % 39 < 19 { 0 } else { 1 };
            let col = if j % 39 < 19 { (j % 39) as f32 - 9. } else { (j % 39) as f32 - 28.5 };
            let k = j + 45;
            let seed = h(k, 16);
            let x = col * (2.12 - 0.055 * row as f32) + (h(k, 11) - 0.5) * 0.65;
            let z = 11. + row as f32 * 2.23 + (h(k, 12) - 0.5) * 0.78;
            let height = 3.05 + 0.68 * h(k, 13) - 0.065 * row as f32;
            let b = r.b + 0.5 * (h(k, 14) * 8.).floor();
            let swing = (b * TAU / 4.).sin();
            let yaw = -1.15 * x + 18. * swing + 12. * (seed - 0.5);
            let bounce = (0.5 - 0.5 * (b * TAU).cos()) * (0.14 + 0.24 * seed) * (1. - 0.8 * r.rx.calm);
            let lean = (b * TAU * 0.5).sin();
            let xf = Xf::trs([x, bounce, z], euler(4. + 4. * lean, yaw, 4. * swing), [height; 3]);
            let design = (h(k, 15) * DESIGNS.len() as f32) as usize;
            let mesh = self.bodies + design;
            let metal = [0.12, 0.92, 0.4, 0.76, 0.3, 0.7][design];
            r.out.draws.push(Draw { mesh, xf, p: [16., seed, 0.035 * lean, 0.], e: [metal, 0., 0., 0.], add: false });
        }
        // Finish the depth ramp behind the last rank and before the booth.
        let mut spill = Draw::at(3, [0., 5., 26.], [20., r.hue, 0.16 * r.gain, 0.]);
        spill.xf = Xf::trs(spill.xf.t, super::xf::I3, [96., 10., 1.]);
        spill.add = true;
        r.out.draws.push(spill);
        // Looking down past the near shoulders, the ray hits the dance
        // floor before the wall. Catch the same spill in those gaps.
        let mut pool = Draw::at(3, [0., 0.025, 13.], [20., r.hue, 0.075 * r.gain, 1.]);
        pool.xf = Xf::trs(pool.xf.t, euler(90., 0., 0.), [96., 26., 1.]);
        pool.add = true;
        r.out.draws.push(pool);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn moving_helmets_fit_the_collar() {
        for design in HELMETS {
            let head = helmet(&decode(DESIGNS[design]).unwrap());
            assert!(head.idx.len() >= 300 * 3);
            assert!(head.idx.iter().all(|&i| (i as usize) < head.verts.len()));
            assert!(head.verts.iter().all(|v| v.pos[0].abs() < 0.1 && v.pos[1].abs() < 0.09));
        }
    }

    #[test]
    fn crowd_records_are_complete_and_indices_are_checked() {
        for data in DESIGNS {
            let m = decode(data).unwrap();
            assert!(m.verts.len() > 2000 && m.idx.len() > 10000);
            assert!(m.outward_share() > 0.99);
            assert!(decode(&data[..data.len() - 1]).is_none());
            let mut bad = data.to_vec();
            bad[12 + m.verts.len() * 28..][..2].fill(255);
            assert!(decode(&bad).is_none());
        }
    }
}
