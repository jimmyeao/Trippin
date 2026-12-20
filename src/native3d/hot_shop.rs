//! A single gather of hot glass, pulled at both ends. The lathe profile
//! controls the big motion. Individual ribs give the spectrum a finer read.
use super::{
    mesh::{self, MeshData},
    rx::Rx,
    show::{Cam, Draw, Frame, Pal, Show},
};
use std::f32::consts::{PI, TAU};

pub struct HotShop;

const STEPS: usize = 96;
const RIBS: usize = 12;

// Index the rows in the vertex shader so neighbouring positions used
// for the tangent share the same profile across every rib.
fn section(x: f32, rx: &Rx, sway: f32) -> [f32; 4] {
    let shoulder = (PI * x).sin().powi(2);
    let taper = (1. - x * x).max(0.).sqrt();
    let waist = 2.15 + 0.45 * rx.bass_fast - 0.91 * rx.kick;
    let inflate = 1.02 + 1.99 * rx.kick + 0.24 * rx.impact;
    let radius = taper * (waist + shoulder * inflate * (1. + 0.16 * sway * x));
    let bend = 0.58 * sway * (PI * x).sin();
    [8.55 * x, radius, bend, x]
}

impl Show for HotShop {
    fn shader(&self) -> &'static str {
        "hot_shop.wgsl"
    }

    fn build(&mut self) -> Vec<MeshData> {
        vec![mesh::grid(STEPS, RIBS * 18), mesh::plane(64., 40.)]
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, _dt: f32, out: &mut Frame) {
        let phase = TAU * rx.clk / 32.;
        let sway = (TAU * rx.clk_bass / 64.).sin();
        out.cam = Cam {
            pos: [2.5 * phase.sin(), 1.22 * phase.cos(), -20.2],
            look: [0., 0., 0.],
            fov: 36.,
        };
        out.g[0] = [phase, 1.12 * sway + 0.38 * rx.kick, STEPS as f32, RIBS as f32];
        out.g[1] = [TAU * rx.clk_mh / 16., sway, rx.bass_fast, rx.kick];
        for (i, hue) in [0.24, 0.48, 0.82].into_iter().enumerate() {
            let [r, g, b] = pal.hue(hue + 0.064 * phase.sin());
            out.g[2 + i] = [r * r, g * g, b * b, 1.];
        }
        for i in 0..RIBS {
            // Meet the lowest band again at the seam.
            let band = (1. - (TAU * i as f32 / RIBS as f32).cos()) * 0.5;
            out.g[5 + i] = [rx.spec_at(band), 0., 0., 0.];
        }
        for j in 0..=STEPS {
            let x = -(PI * j as f32 / STEPS as f32).cos();
            out.g[5 + RIBS + j] = section(x, rx, sway);
        }
        out.draws.push(Draw::at(0, [0.; 3], [0.; 4]));
        out.draws.push(Draw::at(1, [0., 0., 8.], [1., 0., 0., 0.]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hot_glass_closes_only_at_the_poles_and_keeps_clear_of_the_lens() {
        let mut show = HotShop;
        let pal = Pal(vec![[1.; 3]; 8]);
        let mut out = Frame::default();
        let mut rx = Rx::default();
        for k in 0..=8 {
            rx.kick = k as f32 / 8.;
            rx.bass_fast = 1.;
            rx.impact = 1.;
            rx.clk_bass = k as f32 * 8.;
            out.begin();
            show.frame(&rx, &pal, 0., &mut out);
            let rings = &out.g[5 + RIBS..=5 + RIBS + STEPS];
            assert!(rings.windows(2).all(|r| r[0][0] < r[1][0]));
            assert!(rings[0][1] < 0.005 && rings[STEPS][1] < 0.005);
            for ring in &rings[1..STEPS] {
                assert!(ring[1] > 0.);
                assert!(ring[1] * 1.1 + ring[2].abs() < 6.);
                assert!(-out.cam.pos[2] - ring[1] * 1.1 > 12.);
            }
        }
        rx.kick = 0.;
        let rest = section(0., &rx, 0.)[1];
        let bulb = section(0.5, &rx, 0.)[1];
        rx.kick = 1.;
        assert!(section(0., &rx, 0.)[1] < rest);
        assert!(section(0.5, &rx, 0.)[1] > bulb);
    }
}
