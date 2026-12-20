//! One continuous fluted surface from the base of the stem to the rolled lip.
use super::{
    mesh::MeshData,
    rx::Rx,
    show::{Cam, Frame, Geometry, Pal, Show},
};
use std::f32::consts::TAU;

pub struct GloamingGill;

const PLEATS: u32 = 112;
const SIDES: u32 = 8;
const STEPS: u32 = 56;

impl Show for GloamingGill {
    fn geometry(&self) -> Geometry {
        Geometry::Strips
    }
    fn shader(&self) -> &'static str {
        "gloaming_gill.wgsl"
    }
    fn build(&mut self) -> Vec<MeshData> {
        Vec::new()
    }
    fn frame(&mut self, rx: &Rx, pal: &Pal, _dt: f32, out: &mut Frame) {
        let t = TAU * rx.clk / 64.;
        let fit = (out.aspect / 1.58).clamp(0.31, 1.);
        out.cam = Cam {
            pos: [2.7 * t.sin(), (-4.8 + 0.54 * t.cos()) / fit, -10.3 / fit],
            look: [0., 0.38 - (1. - fit) * 0.93, 0.],
            fov: 26.,
        };
        out.g[0] = [t, TAU * rx.clk_mh / 32., rx.kick, rx.bass_fast];
        out.g[1] = [rx.mid_fast, rx.high_fast, out.aspect, fit];
        for i in 0..3 {
            let [r, g, b] = pal.hue(0.22 + i as f32 * 0.32);
            out.g[2 + i] = [r * r, g * g, b * b, rx.spec_at(0.12 + 0.34 * i as f32)];
        }
        out.strips(4, 1, [0.; 4], false);
        out.strips(
            (STEPS + 1) * 2,
            PLEATS * SIDES,
            [1., STEPS as f32, PLEATS as f32, SIDES as f32],
            false,
        );
        out.strips(4, 460, [2., 0., 0., 0.], true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gill_ripple_changes_uniforms_without_respacing_folds() {
        let mut f = Frame::default();
        let mut rx = Rx::default();
        let pal = Pal(vec![]);
        f.aspect = 16. / 9.;
        GloamingGill.frame(&rx, &pal, 0., &mut f);
        let strips = f.strips.clone();
        let cam = f.cam;
        f.begin();
        rx.kick = 1.;
        rx.spec = [0.75; 32];
        GloamingGill.frame(&rx, &pal, 0., &mut f);
        assert_eq!(strips, f.strips);
        assert_eq!(cam.pos, f.cam.pos);
        assert_eq!(f.g[0][2], 1.);
        assert_eq!(f.g[3][3], 0.75);
    }
}
