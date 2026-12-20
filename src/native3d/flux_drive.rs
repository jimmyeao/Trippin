//! Two rows of variable-pitch turbine blades. Each row shares one mesh
//! and draw. The angular index travels with the blade so its band never
//! changes as the rotor turns.
use super::{
    mesh::{self, MeshData},
    rx::Rx,
    show::{Cam, Draw, Frame, Pal, Show},
};
use std::f32::consts::TAU;

pub struct FluxDrive;

const BLADES: usize = 28;

fn rotor() -> MeshData {
    let blade = mesh::grid(32, 24);
    MeshData::combine(
        (0..BLADES)
            .map(|i| {
                let mut m = blade.clone();
                for v in &mut m.verts {
                    v.pos[2] = i as f32;
                }
                m
            })
            .collect(),
    )
}

// Lathe the shroud from the inside wall over the lip to the outer skin.
// Each profile sample is (radius, depth, normal angle from the front).
fn shroud() -> MeshData {
    let profile = [
        (1.063, 0.57, -90_f32),
        (1.063, -0.17, -90.),
        (1.067, -0.197, -62.),
        (1.085, -0.217, -26.),
        (1.106, -0.22, 0.),
        (1.119, -0.219, 18.),
        (1.131, -0.205, 52.),
        (1.142, -0.198, 14.),
        (1.195, -0.196, 6.),
        (1.218, -0.187, 37.),
        (1.232, -0.15, 78.),
        (1.24, 0.56, 90.),
    ];
    let mut m = mesh::grid(256, profile.len() - 1);
    for (row, &(r, z, angle)) in m.verts.chunks_exact_mut(257).zip(&profile) {
        let (radial, front) = angle.to_radians().sin_cos();
        for v in row {
            let (s, c) = (-TAU * v.uv[0].fract()).sin_cos();
            v.pos = [r * c, r * s, z];
            v.n = [radial * c, radial * s, -front];
        }
    }
    m
}

impl Show for FluxDrive {
    fn shader(&self) -> &'static str {
        "flux_drive.wgsl"
    }

    fn build(&mut self) -> Vec<MeshData> {
        vec![mesh::plane(2., 2.), rotor(), shroud()]
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, _dt: f32, out: &mut Frame) {
        let t = TAU * rx.clk / 64.;
        let swing = TAU * rx.clk_mh / 32.;
        let orbit = 0.29 * t.sin();
        let tilt = 0.18 * (2. * t + 0.6).cos();
        let dist = 4.53 / out.aspect.clamp(0.2, 1.);
        out.cam = Cam {
            pos: [
                dist * orbit.sin(),
                dist * tilt.sin(),
                -dist * orbit.cos() * tilt.cos(),
            ],
            look: [0.; 3],
            fov: 34.,
        };
        out.g[0] = [t, swing, rx.kick, rx.bass_fast];
        out.g[1] = [TAU / BLADES as f32, rx.mid_fast, rx.tension, 0.];
        for i in 0..BLADES {
            let x = (i as f32 / BLADES as f32 * 2. - 1.).abs();
            let [r, g, b] = pal.hue(0.09 + 0.63 * x);
            out.g[i + 2] = [r * r, g * g, b * b, rx.spec_at(x)];
        }
        // The backing plate is behind both rows, even with the vents open.
        out.draws.push(Draw::at(0, [0.; 3], [0.; 4]));
        out.draws.push(Draw::at(2, [0.; 3], [3., 0., 0., 0.]));
        for (row, angle) in [
            (1., TAU * rx.clk_bass / 64. + 0.18 * swing.sin()),
            (2., -t + 0.21 * swing.cos()),
        ] {
            out.draws.push(Draw::at(1, [0.; 3], [row, angle, 0., 0.]));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shroud_faces_the_camera_and_has_no_seam() {
        let m = shroud();
        assert!(m.outward_share() > 0.999);
        for row in m.verts.chunks_exact(257) {
            assert_eq!(row[0].pos, row[256].pos);
            assert_eq!(row[0].n, row[256].n);
        }
    }

    #[test]
    fn all_blades_have_a_full_turn_of_profile_samples() {
        let m = rotor();
        let stride = 33 * 25;
        assert_eq!(m.verts.len(), stride * BLADES);
        for (i, blade) in m.verts.chunks_exact(stride).enumerate() {
            assert!(blade.iter().all(|v| v.pos[2] == i as f32));
            for j in 0..33 {
                assert_eq!(blade[j].uv[1], 0.);
                assert_eq!(blade[24 * 33 + j].uv[1], 1.);
            }
        }
    }
}
