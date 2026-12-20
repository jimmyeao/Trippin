use super::{
    lit::h,
    mesh::*,
    rx::Rx,
    show::{Frame, Geometry, Pal, Show},
};
use std::f32::consts::TAU;

struct Drop {
    p: [f32; 2],
    left: f32,
    tau: f32,
    ink: [f32; 4],
    metal: f32,
}
fn paint(pal: &Pal, i: i32, hue: f32) -> ([f32; 4], f32) {
    let colour = |offset, height| {
        let [r, g, b] = mul(super::scenery::vivid(pal.hue(hue + offset), 0.85), 0.9);
        ([r, g, b, height], 0.)
    };
    match i.rem_euclid(6) {
        0 => colour(0., 0.8),
        1 | 4 => ([0.012, 0.012, 0.016, if i % 6 == 1 { 0.45 } else { 0.5 }], 0.),
        2 => colour(0.33, 0.95),
        3 => ([1., 0.66, 0.26, 0.7], 1.),
        _ => colour(0.66, 0.85),
    }
}
impl Marble {
    fn drop_at(&mut self, p: [f32; 2], r: f32, tau: f32, (ink, metal): ([f32; 4], f32)) {
        // A second ring at the same site inherits the unspent area.
        let mut left = (self.k[1] * r).powi(2);
        self.drops.retain(|d| {
            if d.p == p {
                left += d.left;
                false
            } else {
                true
            }
        });
        if self.drops.len() == 4 {
            self.drops.remove(0);
        }
        self.drops.push(Drop { p, left, tau, ink, metal });
    }
}

pub struct Marble {
    k: [f32; 5],
    prev: Option<f32>,
    beat: Option<f32>,
    laid: bool,
    count: i32,
    rate: f32,
    angle: f32,
    ridge: f32,
    drops: Vec<Drop>,
}
impl Default for Marble {
    fn default() -> Self {
        Self {
            k: [1., 1., 0.6, 1., 1.],
            prev: None,
            beat: None,
            laid: false,
            count: 0,
            rate: 2.,
            angle: 0.,
            ridge: 1.,
            drops: Vec::new(),
        }
    }
}
impl Show for Marble {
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
            param("swirl", "Swirl", 0., 3., 1.),
            param("dropSize", "Drop size", 0.4, 2., 1.),
            param("comb", "Comb", 0., 2., 0.6),
            param("shine", "Shine", 0., 2., 1.),
            param("relief", "Relief", 0., 3., 1.),
        ]
    }
    fn set_params(&mut self, v: &[f32]) {
        for (a, b) in self.k.iter_mut().zip(v) {
            *a = *b;
        }
    }
    fn cut_in(&mut self) {
        self.prev = None;
        self.beat = None;
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        let dt = dt.clamp(0.0001, 1. / 30.);
        let [swirl, _, comb, shine, relief] = self.k;
        let beat = rx.beat_s;
        let prev = self.beat.replace(beat).unwrap_or(beat);
        let bar = (beat / 4.).floor() as i32;
        let stroke = (beat / 32.).floor() as i32;
        let pick = |i| paint(pal, i, stroke as f32 * 0.17);
        if (prev / 4.).floor() as i32 != bar {
            self.count = 0;
        }
        if rx.kick_onset && rx.calm < 0.6 {
            self.drop_at(
                [0.22 + 0.56 * h(bar, 1), 0.25 + 0.5 * h(bar, 2)],
                0.04 + 0.05 * rx.bass_fast,
                0.12,
                pick(bar * 4 + self.count),
            );
            self.count += 1;
        }
        if rx.calm >= 0.6 && (prev / 8.).floor() != (beat / 8.).floor() {
            let n = (beat / 8.).floor() as i32;
            self.drop_at([0.25 + 0.5 * h(n, 5), 0.3 + 0.4 * h(n, 6)], 0.13, 1.2, pick(n));
        }
        if rx.dropped {
            for i in 0..4 {
                let (s, c) = ((h(bar, 7) + i as f32 * 0.25) * TAU).sin_cos();
                self.drop_at([0.5 + 0.2 * c * 9. / 16., 0.5 + 0.2 * s], 0.1, 0.25, pick(i * 2 + bar));
            }
        }
        let g = &mut out.g;
        g[0] = [dt, (-dt / 2.).exp(), (!self.laid) as u8 as f32, self.drops.len() as f32];
        if !self.laid {
            for i in 0..8 {
                let (ink, m) = paint(pal, i as i32, 0.);
                g[16 + i] = ink;
                g[24 + i / 4][i % 4] = m;
            }
            self.laid = true;
        }
        for (i, d) in self.drops.iter_mut().enumerate() {
            let area = d.left * (1. - (-dt / d.tau).exp());
            d.left -= area;
            g[8 + i] = [d.p[0], d.p[1], area, d.metal];
            g[12 + i] = d.ink;
        }
        self.drops.retain(|d| d.left > 1e-6);
        self.ridge += ((0.8 + 0.9 * rx.bass_fast) * relief - self.ridge) * (1. - (-6. * dt).exp());
        g[1] = [shine, self.ridge, rx.high_fast, rx.gain(0.8, 1.2)];
        let span = if rx.calm > 0.5 { 8. } else { 4. };
        let ease = |t: f32| {
            let x = (t / span).clamp(0., 1.);
            x * x * (3. - 2. * x)
        };
        let phase = beat.rem_euclid(32.);
        let pull = comb * 0.12 * (ease(phase) - ease(phase - (beat - prev).rem_euclid(4096.)));
        let sign = if stroke & 2 == 0 { 1. } else { -1. };
        g[2] = if stroke & 1 == 0 { [sign, 0., pull, h(stroke, 9)] } else { [0., sign, pull, h(stroke, 9)] };
        let delta = super::scenery::clock_delta(&mut self.prev, rx.clk);
        self.rate += (delta / dt - self.rate) * (1. - (-dt * 2.).exp());
        self.angle += dt * 0.05 * self.rate.clamp(0.5, 4.);
        let a = self.angle;
        let w = swirl
            * (rx.phrase * 0.5 + 0.4).sin()
            * (0.35 + 0.5 * rx.bass_slow + 0.8 * rx.impact)
            * (self.rate * 0.5).clamp(0.2, 2.)
            * (1. - 0.8 * rx.calm);
        g[3] = [0.5 + 0.1 * a.sin(), 0.5 + 0.08 * (a * 1.3).cos(), w, 0.32];
        g[4] = [0.5 + 0.3 * (a * 0.7 + 2.).cos(), 0.5 + 0.22 * (a * 0.9).sin(), -0.6 * w, 0.18];
    }
}
