//! A closed shell per shard. The vertex shader turns both skins and
//! the four fracture faces as one rigid body about the shard centre.
use super::{
    mesh::MeshData,
    rx::Rx,
    show::{Cam, Frame, Geometry, Pal, Show},
};
use std::f32::consts::TAU;

pub struct NacreVow;

const ROWS: u32 = 7;
const SECTORS: u32 = 11;
const STEPS: u32 = 16;

impl Show for NacreVow {
    fn geometry(&self) -> Geometry {
        Geometry::Strips
    }
    fn shader(&self) -> &'static str {
        "nacre_vow.wgsl"
    }
    fn build(&mut self) -> Vec<MeshData> {
        Vec::new()
    }
    fn frame(&mut self, rx: &Rx, pal: &Pal, _dt: f32, out: &mut Frame) {
        let t = TAU * rx.clk / 64.;
        let fit = (out.aspect / 0.92).clamp(0.26, 1.);
        out.cam = Cam {
            pos: [1.37 * t.sin(), 1.62 + 0.72 * t.cos(), -11.5 / fit],
            look: [0., -0.08, 0.],
            fov: 27.,
        };
        out.g[0] = [t, TAU * rx.clk_mh / 32., rx.kick, rx.bass_fast];
        out.g[1] = [rx.mid_fast, rx.high_fast, out.aspect, fit];
        for i in 0..3 {
            let [r, g, b] = pal.hue(0.21 + i as f32 * 0.33);
            out.g[2 + i] = [r * r, g * g, b * b, rx.spec_at(0.12 + 0.34 * i as f32)];
        }
        out.strips(4, 1, [0.; 4], false);
        out.strips(
            2 * (STEPS + 1),
            ROWS * SECTORS * (2 * STEPS + 4),
            [1., STEPS as f32, SECTORS as f32, ROWS as f32],
            false,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn porcelain_breaks_without_changing_topology_or_camera() {
        let mut frame = Frame::default();
        let mut rx = Rx::default();
        let pal = Pal(vec![]);
        for aspect in [16. / 9., 9. / 16.] {
            frame.begin();
            frame.aspect = aspect;
            rx.kick = 0.;
            NacreVow.frame(&rx, &pal, 0., &mut frame);
            let strips = frame.strips.clone();
            let camera = frame.cam.pos;
            frame.begin();
            rx.kick = 1.;
            NacreVow.frame(&rx, &pal, 0., &mut frame);
            assert_eq!(frame.strips, strips);
            assert_eq!(frame.cam.pos, camera);
            assert_eq!(frame.g[0][2], 1.);
            assert_eq!(frame.strips[1].1, ROWS * SECTORS * (2 * STEPS + 4));
        }
    }
}
