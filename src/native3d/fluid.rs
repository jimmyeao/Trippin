use super::{
    mesh::*,
    rx::Rx,
    show::{Frame, Geometry, Pal, Show},
};
use std::f32::consts::TAU;

pub struct Fluid {
    k: [f32; 6],
    prev: Option<f32>,
    orbit: f32,
    ink: f32,
    colour: V3,
}
impl Default for Fluid {
    fn default() -> Self {
        Self { k: [40., 1.6, 1.6, 1., 1., 0.8], prev: None, orbit: 0., ink: 0., colour: [0.; 3] }
    }
}
impl Show for Fluid {
    fn shader(&self) -> &'static str {
        "paint.wgsl"
    }
    fn geometry(&self) -> Geometry {
        Geometry::Screen
    }
    fn build(&mut self) -> Vec<MeshData> {
        Vec::new()
    }
    fn params(&self) -> Vec<crate::showparams::ParamDef> {
        use super::stage::param;
        vec![
            param("swirl", "Swirl", 0., 80., 40.),
            param("dyeLife", "Dye life", 0.5, 8., 1.6),
            param("flowLife", "Flow life", 0.3, 6., 1.6),
            param("splatSize", "Splat size", 0.3, 2.5, 1.),
            param("force", "Force", 0.2, 3., 1.),
            param("shine", "Shine", 0., 2., 0.8),
        ]
    }
    fn set_params(&mut self, v: &[f32]) {
        for (a, b) in self.k.iter_mut().zip(v) {
            *a = *b;
        }
    }
    fn cut_in(&mut self) {
        self.prev = None;
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        let dt = dt.min(1. / 30.);
        let [swirl, dye, flow, size, force, shine] = self.k;
        let live = 1. - 0.75 * rx.calm;
        let phrase = rx.beat_s * TAU / 64.;
        let swing = (phrase * 0.5 + 0.4).sin();
        self.orbit += super::scenery::clock_delta(&mut self.prev, rx.clk) * 0.3 * swing;
        let hue = rx.beat_s / 128.;
        let rad = 0.03 * size;
        let aspect = 16. / 9.;
        let g = &mut out.g;
        g[0] = [
            dt,
            (-dt / flow).exp(),
            (-0.7 * dt / (dye * (1. + 1.5 * rx.calm))).exp(),
            swirl * (0.6 + 0.6 * rx.mid_slow),
        ];
        let [r, gc, b] = pal.at(hue);
        g[1] = [r, gc, b, shine];
        g[2][0] = rx.gain(0.75, 1.3);
        // Each slot has independent force and pigment footprints.
        for (i, band) in [rx.bass_fast, rx.mid_fast, rx.high_fast].into_iter().enumerate() {
            let (s, c) = (self.orbit + i as f32 * TAU / 3.).sin_cos();
            let radius = 0.26 + 0.06 * (rx.clk * (46. * TAU / 4096.) + i as f32 * 2.).sin();
            let d = norm([c / aspect, s, 0.]);
            let amt = (0.25 + 1.1 * band) * live * force * 7. * dt;
            let sign = (swing * 8.).tanh();
            g[4 + i] = [0.5 + c * radius / aspect, 0.5 + s * radius, rad * (1. + band), rad * 0.8 * (1. + 0.6 * band)];
            g[9 + i] = [(-s / aspect * sign - 0.3 * d[0]) * amt, (c * sign - 0.3 * d[1]) * amt, 0., 0.];
            let amount = (0.035 + 0.15 * band + 0.38 * rx.mid_fast) * live * dt * 60.;
            let [r, gc, b] = mul(pal.hue(hue + i as f32 * 0.33), amount);
            g[14 + i] = [r, gc, b, amount];
        }
        g[12] = [0.; 4];
        if rx.kick_onset {
            // Push tangentially through the dyed annulus. A small splat in
            // empty water can disappear almost entirely under projection.
            let (s, c) = (self.orbit + 1.25 * phrase.sin()).sin_cos();
            let radius = 0.205 + 0.055 * (2. * phrase).cos();
            let speed = 1.8 * (1.55 + 2.4 * rx.bass_fast) * force;
            // Carry the impulse through the rest of the tank as a broad
            // circulation. Reverse with the phrase like the three jets.
            let turn = swing.signum();
            // A tank-wide turn swirled everything into one disc, even pulsed
            // on the kick (kicks every beat add up). The kick stays in the jet.
            let spin = 0.0 * turn;
            // The circulation moves the field. Keep the jet local so
            // its two counter-rotating curls fit inside the dyed ring.
            g[7] = [0.5 + c * radius / aspect, 0.5 + s * radius, rad * 2.6, rad * 1.05];
            g[12] = [(-s * turn - 0.35 * c) * speed / aspect, (c * turn - 0.35 * s) * speed, spin, 0.];
            self.colour = pal.hue(hue + 0.5 + 0.15 * phrase.sin());
            self.ink = 0.9;
        }
        let amount = self.ink * dt * (18. + 36. * rx.mid_fast);
        let [r, gc, b] = mul(self.colour, amount);
        g[17] = [r, gc, b, amount];
        self.ink *= (-dt * 20.).exp();
        g[8] = [0.5, 0.5, rad * 4., 0.];
        g[13] = [0., 5.4 * rx.impact * force * dt, 0., 0.];
    }
}
