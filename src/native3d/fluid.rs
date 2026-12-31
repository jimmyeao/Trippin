use super::{
    mesh::*,
    rx::{KickStroke, Rx},
    show::{Frame, Geometry, Pal, Show},
};
use std::f32::consts::TAU;

pub struct Fluid {
    k: [f32; 6],
    formation: f32,
    prev: Option<f32>,
    orbit: f32,
    ink: f32,
    stroke: KickStroke,
    colour: V3,
}
impl Default for Fluid {
    fn default() -> Self {
        Self { k: [40., 1.6, 1.6, 1., 1., 0.8], formation: 0., prev: None, orbit: 0., ink: 0., stroke: KickStroke::default(), colour: [0.; 3] }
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
            param("formation", "Formation", 0., 1., 0.),
        ]
    }
    fn set_params(&mut self, v: &[f32]) {
        self.formation = v.get(self.k.len()).copied().unwrap_or_default().clamp(0., 1.);
        for (a, b) in self.k.iter_mut().zip(v) {
            *a = *b;
        }
    }
    fn cut_in(&mut self) {
        self.prev = None;
        self.stroke = KickStroke::default();
        self.ink = 0.;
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
        // The paint simulation always uses its own 16:9 grid. Move only
        // the pigment sources in display space, never stretch old ink.
        let [_, ribbon, cross, pools] = super::stage::formation(rx.beat_s);
        let portrait = out.aspect < 1.;
        let reach = 0.23 + 0.11 * rx.bass_slow.clamp(0., 1.);
        let width = 0.09 + 0.11 * rx.mid_slow.clamp(0., 1.);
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
        g[2][1] = self.stroke.step(rx, dt) * force.min(1.5) * (0.72 + 0.28 * rx.bass_fast);
        // Each slot has independent force and pigment footprints.
        for (i, band) in [rx.bass_fast, rx.mid_fast, rx.high_fast].into_iter().enumerate() {
            let (s, c) = (self.orbit + i as f32 * TAU / 3.).sin_cos();
            let radius = 0.26 + 0.06 * (rx.clk * (46. * TAU / 4096.) + i as f32 * 2.).sin();
            let d = norm([c / aspect, s, 0.]);
            let amt = (0.25 + 1.1 * band) * live * force * 7. * dt;
            let sign = (swing * 8.).tanh();
            g[4 + i] = [0.5 + c * radius / aspect, 0.5 + s * radius, rad * (1. + band), rad * 0.8 * (1. + 0.6 * band)];
            if self.formation > 0. {
                // Unroll the orbit across the long axis, weave the three
                // voices through one another, then separate their eddies.
                let side = i as f32 - 1.;
                let along = ribbon * (0.18 * side + 0.17 * self.orbit.sin())
                    + cross * reach * c + pools * (0.27 * side + 0.075 * c);
                let across = width * (ribbon * c + cross * 2. * s * c + pools * s);
                let (x, y) = if portrait { (-across, along) } else { (along, across) };
                let blend = self.formation * (ribbon + cross + pools);
                let jet = &mut g[4 + i];
                jet[0] += self.formation * x - blend * (jet[0] - 0.5);
                jet[1] += self.formation * y - blend * (jet[1] - 0.5);
            }
            g[9 + i] = [(-s / aspect * sign - 0.3 * d[0]) * amt, (c * sign - 0.3 * d[1]) * amt, 0., 0.];
            let amount = (0.035 + 0.15 * band + 0.38 * rx.mid_fast) * live * dt * 60.;
            let [r, gc, b] = mul(pal.hue(hue + i as f32 * 0.33), amount);
            g[14 + i] = [r, gc, b, amount];
        }
        g[12] = [0.; 4];
        g[19] = [0.; 4];
        if rx.kick_onset {
            // Strike where pigment is arriving, not at an independent
            // orbital phase that can put the impulse in clear water.
            let speed = 1.8 * (1.55 + 2.4 * rx.bass_fast) * force;
            let turn = swing.signum();
            for (j, (spot, velocity)) in [(7, 12), (18, 19)].into_iter().enumerate() {
                let jet = g[4 + j];
                let (s, c) = (self.orbit + j as f32 * TAU / 3.).sin_cos();
                let impulse = if j == 0 { speed } else { -0.72 * speed };
                g[spot] = [jet[0], jet[1], rad * 2.55, rad * 1.05];
                g[velocity] = [(-s * turn - 0.35 * c) * impulse / aspect, (c * turn - 0.35 * s) * impulse, 0., 0.];
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moving_sources_stay_in_view_and_carry_the_kick_with_them() {
        let mut rx = Rx::default();
        rx.kick_onset = true;
        rx.mid_slow = 1.;
        rx.bass_slow = 1.;
        let mut f = Frame::default();
        let pal = Pal(Vec::new());
        for aspect in [16. / 9., 9. / 16.] {
            let mut show = Fluid { formation: 1., ..Fluid::default() };
            f.aspect = aspect;
            for step in 0..=1920 {
                rx.beat_s = step as f32 / 30.;
                rx.clk = rx.beat_s;
                f.begin();
                show.frame(&rx, &pal, 1. / 60., &mut f);
                for jet in &f.g[4..7] {
                    assert!(jet[..2].iter().all(|v| (0.14..=0.86).contains(v)));
                }
                assert_eq!(&f.g[7][..2], &f.g[4][..2]);
                assert_eq!(&f.g[18][..2], &f.g[5][..2]);
                if step == 48 * 30 {
                    let axis = usize::from(aspect < 1.);
                    assert!(f.g[6][axis] - f.g[4][axis] > 0.38);
                }
            }
        }
    }
}
