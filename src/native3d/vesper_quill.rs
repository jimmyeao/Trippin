//! The quill and both vanes share a twisting spine. Each barb grows along
//! its own strip so the wind can part the tips without deforming the root.
use super::{
    mesh::MeshData,
    rx::Rx,
    show::{Cam, Frame, Geometry, Pal, Show},
};
use std::f32::consts::TAU;

pub struct VesperQuill;

impl Show for VesperQuill {
    fn geometry(&self) -> Geometry {
        Geometry::Strips
    }
    fn shader(&self) -> &'static str {
        "vesper_quill.wgsl"
    }
    fn build(&mut self) -> Vec<MeshData> {
        Vec::new()
    }
    fn frame(&mut self, rx: &Rx, pal: &Pal, _dt: f32, out: &mut Frame) {
        let t = TAU * rx.clk / 64.;
        let portrait = (1.5 - out.aspect).clamp(0., 1.);
        out.cam = Cam {
            pos: [2.3 * t.sin(), 1.45 * t.cos(), -15. - 10. * portrait],
            look: [0., 0., 0.],
            fov: 34.,
        };
        out.g[0] = [t, TAU * rx.clk_mh / 32., rx.kick, rx.bass_fast];
        out.g[1] = [0.29 + 1.19 * portrait, TAU * rx.clk_bass / 32., 0., 0.];
        for j in 0..32 {
            let x = j as f32 / 31.;
            let [r, g, b] = pal.hue(0.09 + 0.83 * x);
            out.g[2 + j] = [r * r, g * g, b * b, rx.spec_at(x)];
        }
        // Pass the subdivisions to the vertex shader with each draw.
        const BARBS: u32 = 360;
        const STEPS: u32 = 28;
        out.strips(4, 1, [0.; 4], false);
        out.strips(2 * (STEPS + 1), 2 * BARBS, [1., BARBS as f32, STEPS as f32, 0.], false);
        out.strips(514, 1, [2., 1., 256., 0.], false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feather_turns_upright_in_portrait_and_the_breeze_only_moves_the_mesh() {
        let mut f = Frame::default();
        let mut rx = Rx::default();
        let pal = Pal(vec![]);
        VesperQuill.frame(&rx, &pal, 0., &mut f);
        let angle = f.g[1][0];
        let strips = f.strips.clone();
        f.begin();
        f.aspect = 9. / 16.;
        VesperQuill.frame(&rx, &pal, 0., &mut f);
        assert!(f.g[1][0] > angle + 1.);
        let cam = f.cam;
        f.begin();
        rx.kick = 1.;
        VesperQuill.frame(&rx, &pal, 0., &mut f);
        assert_eq!(f.cam.pos, cam.pos);
        assert_eq!(f.strips, strips);
        assert_eq!(f.g[0][2], 1.);
    }
}
