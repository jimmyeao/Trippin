//! Rows of overlapping scales on a continuous skin. The camera looks
//! across the body in landscape and along its vertical sweep in portrait.
use super::{
    mesh::MeshData,
    rx::Rx,
    show::{Cam, Frame, Geometry, Pal, Show},
};
use std::f32::consts::{FRAC_PI_2, TAU};

pub struct MalachiteCoil;

const ROWS: u32 = 84;
const SCALES: u32 = 26;
const STRIPS: u32 = 4;
const STEPS: u32 = 10;

impl Show for MalachiteCoil {
    fn geometry(&self) -> Geometry {
        Geometry::Strips
    }
    fn shader(&self) -> &'static str {
        "malachite_coil.wgsl"
    }
    fn build(&mut self) -> Vec<MeshData> {
        Vec::new()
    }
    fn frame(&mut self, rx: &Rx, pal: &Pal, _dt: f32, out: &mut Frame) {
        let t = TAU * rx.clk / 64.;
        let portrait = out.aspect < 1.;
        let distance = 13. / out.aspect.min(1.).max(0.48);
        out.cam = Cam {
            pos: [1.65 * t.sin(), 0.82 * t.cos(), -distance],
            look: [0., 0., 0.],
            fov: 31.,
        };
        out.g[0] = [t, TAU * rx.clk_bass / 32., rx.kick, rx.bass_fast];
        out.g[1] = [
            if portrait { FRAC_PI_2 } else { 0. },
            rx.mid_fast,
            TAU * rx.clk_mh / 32.,
            STEPS as f32,
        ];
        // Pack four frequency regions. The shader interpolates fixed
        // lanes so no computed array subscripts reach Metal.
        for j in 0..4 {
            let [r, g, b] = pal.hue(0.11 + j as f32 * 0.255);
            let spectrum = (0..8)
                .map(|i| rx.spec_at((8 * j + i) as f32 / 31.))
                .sum::<f32>()
                / 8.;
            out.g[2 + j] = [r * r, g * g, b * b, spectrum];
        }
        let params = |kind| [kind, ROWS as f32, SCALES as f32, STRIPS as f32];
        out.strips(4, 1, params(0.), false);
        out.strips(2 * (ROWS * 2 + 1), SCALES, params(1.), false);
        out.strips(2 * (STEPS + 1), ROWS * SCALES * STRIPS, params(2.), false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coil_pulse_keeps_the_lens_and_scale_count_fixed() {
        let mut f = Frame::default();
        let pal = Pal(vec![]);
        let mut rx = Rx::default();
        for aspect in [16. / 9., 9. / 16.] {
            f.begin();
            f.aspect = aspect;
            rx.kick = 0.;
            MalachiteCoil.frame(&rx, &pal, 0., &mut f);
            let cam = f.cam;
            let strips = f.strips.clone();
            assert_eq!(f.g[1][0] > 1., aspect < 1.);
            assert_eq!(strips.len(), 3);
            assert_eq!(strips[2].1, ROWS * SCALES * STRIPS);
            f.begin();
            rx.kick = 1.;
            MalachiteCoil.frame(&rx, &pal, 0., &mut f);
            assert_eq!(cam.pos, f.cam.pos);
            assert_eq!(strips, f.strips);
            assert_eq!(f.g[0][2], 1.);
        }
    }
}
