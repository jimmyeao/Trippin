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

#[derive(Default)]
pub(super) struct Crowd {
    first: usize,
}
impl Crowd {
    pub fn build(&mut self, m: &mut Vec<MeshData>) {
        self.first = m.len();
        m.extend(DESIGNS.iter().map(|d| decode(d).expect("invalid embedded TCRW robot")));
    }
    pub fn draw(&self, r: &mut PartPool<'_>) {
        // The source loop is nine rows of eighteen. Keep the slow, continuous
        // upper-body drift separate from the grid-locked bounce.
        for j in 0..9 * 18 {
            let seed = h(j, 16);
            let x = ((j % 18) as f32 - 8.5) * 2.5 + (h(j, 11) - 0.5) * 1.2;
            let z = 1.5 + (j / 18) as f32 * 2.6 + (h(j, 12) - 0.5) * 1.2;
            let height = 3. + h(j, 13);
            let yaw = (h(j, 14) - 0.5) * 40.;
            let phase = r.b - if seed < 0.15 { 0.5 } else { 0. };
            let bounce =
                (0.5 - 0.5 * (phase * TAU).cos()).powi(3) * (1. - r.rx.calm) * (0.05 + 0.09 * seed) * (1. + r.rx.kick);
            let sway = (r.t * TAU * 0.25 + seed * 20.).sin() * (0.03 + 0.05 * r.rx.lum);
            let xf = Xf::trs([x, bounce, z], euler(0., yaw, 0.), [height; 3]);
            let mesh = self.first + (h(j, 15) * DESIGNS.len() as f32) as usize;
            r.out.draws.push(Draw { mesh, xf, p: [16., seed, sway / height, 0.], e: [0.; 4], add: false });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
