//! Suspended optical sculpture. A fibre and its terminal are sampled
//! from the same curve in two instanced strip draws.
use super::{
    mesh::MeshData,
    rx::Rx,
    show::{Cam, Frame, Geometry, Pal, Show},
};
use std::f32::consts::TAU;

pub struct LyraCascade;

impl Show for LyraCascade {
    fn geometry(&self) -> Geometry {
        Geometry::Strips
    }
    fn shader(&self) -> &'static str {
        "lyra_cascade.wgsl"
    }
    fn build(&mut self) -> Vec<MeshData> {
        Vec::new()
    }
    fn frame(&mut self, rx: &Rx, pal: &Pal, _dt: f32, out: &mut Frame) {
        let swing = TAU * rx.clk / 64.;
        out.cam = Cam { pos: [3.1 * swing.sin(), -1.4 + 1.6 * swing.cos(), -15.4], look: [0., 0.36, 0.], fov: 35. };
        out.g[0] = [swing, TAU * rx.clk_mh / 32., rx.kick, rx.bass_fast];
        for j in 0..32 {
            let u = j as f32 / 31.;
            let [r, g, b] = pal.hue(0.09 + 0.86 * u);
            out.g[j + 1] = [r * r, g * g, b * b, rx.spec_at(u)];
        }
        const STRANDS: u32 = 192 * 12;
        out.strips(4, 1, [0.; 4], true);
        out.strips(42, STRANDS, [1., 0., 0., 0.], true);
        out.strips(4, STRANDS, [2., 0., 0., 0.], true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hit_moves_the_fringe_without_moving_the_camera_or_respacing_the_strands() {
        let mut rx = Rx::default();
        rx.clk = 11.;
        let pal = Pal(vec![[0.7, 0.1, 0.4]; 8]);
        let (mut quiet, mut hit) = (Frame::default(), Frame::default());
        LyraCascade.frame(&rx, &pal, 0., &mut quiet);
        rx.kick = 1.;
        rx.spec = [1.; 32];
        LyraCascade.frame(&rx, &pal, 1. / 60., &mut hit);
        assert_eq!(quiet.cam.pos, hit.cam.pos);
        assert_eq!(quiet.cam.look, hit.cam.look);
        assert_eq!(quiet.strips, hit.strips);
        assert_eq!(hit.strips[1].1, hit.strips[2].1);
        assert_eq!(hit.g[0][2], 1.);
        for j in 1..=32 {
            assert_eq!(&quiet.g[j][..3], &hit.g[j][..3]);
            assert_eq!(hit.g[j][3], 1.);
        }
    }
}
