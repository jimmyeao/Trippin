use super::{
    lit::smooth01,
    mesh::*,
    rx::{KickStroke, Rx},
    show::{Frame, Geometry, Pal, Show},
};
use std::f32::consts::TAU;

use super::{
    gear::{self, Material},
    private::{Factory, Mode, Passes},
    show::Cam,
    stage::BeatClock,
    xf::{Xf, euler},
};

pub fn build(b: &Factory<'_>, p: &mut Passes, s: &crate::gfx::Statics) {
    use wgpu::BindingResource::{Sampler, TextureView as T};
    let vol = b.texture("laser light and smoke", [96, 32, 120], wgpu::TextureUsages::STORAGE_BINDING);
    let clamp = b.linear();
    p.steps.push(b.step(
        "splat",
        &[b.frame(), (2, T(&s.noise3_view)), (3, Sampler(&s.repeat)), (4, T(&vol))],
        [24, 8, 30],
    ));
    p.layers.push(b.layer(
        "vs_full",
        "fs_smoke",
        Mode::Smoke,
        &[b.frame(), (2, T(&s.noise3_view)), (3, Sampler(&s.repeat)), (5, T(&vol)), (6, Sampler(&clamp))],
        3,
        1,
    ));
    let air = [b.frame(), (2, T(&s.noise3_view)), (3, Sampler(&s.repeat))];
    p.layers.push(b.layer("vs_sheet", "fs_sheet", Mode::Add, &air, 4 * 6, 84));
    p.layers.push(b.layer("vs_beam", "fs_beam", Mode::Add, &air, 6, 84));
}

fn aim(k: usize, p: usize, j: usize, beat: f32, spread: f32, scan: f32, rx: &Rx) -> V3 {
    let floor = p >= 4;
    let x = j as f32 / 6.5 - 1.;
    let px = (p % 4) as f32 / 1.5 - 1.;
    let sp = spread * (0.8 + 0.5 * rx.bass_fast);
    let arc = |a: f32, el| [a.sin(), el, -a.cos()];
    let phase = beat * TAU;
    let angle = j as f32 * TAU / 14.;
    let d = match k {
        1 => {
            let a = angle + phase * 0.25 * if p % 2 == 0 { 1. } else { -1. };
            let axis = norm([-px * 0.15 + scan, if floor { 0.25 } else { -0.18 }, -1.]);
            let u = norm(cross(axis, [0., 1., 0.]));
            let v = cross(u, axis);
            add(axis, mul(add(mul(u, a.cos()), mul(v, a.sin())), (0.16 + 0.12 * rx.mid_fast) * sp))
        }
        2 => arc(
            x * 0.9 * sp + scan,
            (if floor { 0.08 } else { -0.06 })
                + scan * 0.38
                + (0.02 + 0.05 * rx.high_fast) * (x * 4. + phase * 0.25 + p as f32).sin(),
        ),
        3 => arc((-px * 0.5 + x * 0.18) * sp, if floor { 0.4 } else { -0.2 + 0.05 * x }),
        4 => {
            arc((x * 0.22 + 0.7 * (phase * 0.125 + p as f32 * 0.4).sin()) * sp + scan, if floor { 0.3 } else { -0.12 })
        }
        5 => {
            let a = angle + p as f32 * 0.7 + phase / 128.;
            [a.cos() * 0.55 * sp, a.sin() * 0.385 * sp + if floor { 0.3 } else { -0.1 }, -1.]
        }
        _ => arc(x * 0.75 * sp, (if floor { 0.32 } else { -0.16 + 0.06 * (phase / 128.).sin() }) + scan * 0.32),
    };
    norm(d)
}
fn colour(h: f32) -> V3 {
    [0., 4., 2.].map(|x| (((h * 6. + x).rem_euclid(6.) - 3.).abs() - 1.).clamp(0., 1.))
}

pub struct Lasers {
    scan: Scan,
    stroke: KickStroke,
    k: [f32; 5],
    clock: BeatClock,
    wind: V3,
    density: f32,
    frame: u32,
}
impl Default for Lasers {
    fn default() -> Self {
        Self {
            k: [1., 1., 1., 0.3, 1.],
            scan: Scan::default(),
            stroke: KickStroke::default(),
            clock: BeatClock::default(),
            wind: [0.; 3],
            density: 0.75,
            frame: 0,
        }
    }
}
#[derive(Default)]
struct Scan {
    index: usize,
    from: f32,
    angle: f32,
    age: f32,
}
impl Scan {
    fn step(&mut self, onset: bool, dt: f32) -> f32 {
        const STOPS: [f32; 6] = [0., 0.095, 0.19, 0.095, 0., -0.095];
        if onset {
            self.index = (self.index + 1) % STOPS.len();
            self.from = self.angle;
            self.age = 0.;
        }
        self.age += dt;
        self.angle = self.from + (STOPS[self.index] - self.from) * smooth01(self.age / 0.08);
        self.angle
    }
}
impl Show for Lasers {
    fn shader(&self) -> &'static str {
        "lasers.wgsl"
    }
    fn geometry(&self) -> Geometry {
        Geometry::Instanced
    }
    fn build(&mut self) -> Vec<MeshData> {
        vec![
            gear::truss(13.2, 0.29),
            gear::truss(7.1, 0.29),
            rounded_box([0.36, 0.2, 0.42], 0.03, 3),
            rounded_box([0.01, 0.16, 0.30], 0.004, 1),
            rounded_box([0.14, 0.07, 0.01], 0.004, 1),
        ]
    }
    fn params(&self) -> Vec<crate::showparams::ParamDef> {
        use super::stage::param;
        vec![
            param("beams", "Beams", 0.2, 2., 1.),
            param("spread", "Spread", 0.4, 1.6, 1.),
            param("hazeAmt", "Haze", 0., 2., 1.),
            param("colour", "Colour", 0., 1., 0.3),
            param("drift", "Drift", 0., 2., 1.),
        ]
    }
    fn set_params(&mut self, v: &[f32]) {
        for (a, b) in self.k.iter_mut().zip(v) {
            *a = *b;
        }
    }

    fn cut_in(&mut self) {
        self.scan = Scan::default();
        self.stroke = KickStroke::default();
    }
    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        let [beams, spread, haze, hue, drift] = self.k;
        let beat = self.clock.step(rx.beat_s);
        let scan = self.scan.step(rx.kick_onset, dt);
        let fan = 1. + 0.25 * self.stroke.step(rx, dt);
        let spread = spread * fan;
        let block = (beat / 16.).floor() as i32;
        let order = [0, 1, 2, 4, 3, 1, 5, 2, 0, 4];
        let old = order[(block - 1).rem_euclid(10) as usize];
        let new = order[block.rem_euclid(10) as usize];
        let t = smooth01(beat.rem_euclid(16.));
        let blend = |w: [f32; 6]| w[old] * (1. - t) + w[new] * t;
        let sheet = blend([0.45, 0.6, 1., 0., 0.7, 0.]);
        let beam = blend([1., 0.3, 0.35, 1., 0.6, 1.]);
        let close = blend([0., 1., 0., 0., 0., 0.]);
        let sw = -(beat.rem_euclid(32.) * TAU / 64.).cos() * drift;
        let (pos, look) = match (beat / 32.).floor().rem_euclid(4.) as i32 {
            0 => ([sw * 2.5, 1.7, -16.], [0., 3.8, 0.]),
            1 => ([-4. + 1.5 * sw, 2.2, -15.], [0.5, 4., 0.]),
            2 => ([1. + sw, 0.9, -10.], [0., 6.5, -4.]),
            _ => ([sw * 2., 7.5, -22.], [0., 3.2, 0.]),
        };
        out.cam = Cam { pos, look, fov: 60. };
        super::stage::haze(out, rx, pal, 0, []);
        let h = (block as f32 - 1. + t) * 0.17 + beat / 2048.;
        let a = colour(h);
        let b = colour(h + 0.33 * hue + 0.1);
        let gain = beams * rx.gain(0.85, 1.2);
        self.density += (0.75 + 0.6 * rx.tension + 0.5 * rx.impact - self.density) * (1. - (-1.5 * dt).exp());
        self.wind = add(self.wind, mul([0.15 * (beat * TAU / 256.).sin(), 0.05, -0.3 - 0.25 * rx.tension], dt));
        out.g[0] = [self.wind[0], self.wind[1], self.wind[2], self.density * haze];
        out.g[1] = [sheet, beam, close, self.frame as f32];
        out.g[2] = [fan, scan, 0., 0.];
        self.frame = (self.frame + 1) % 64;
        for (i, c) in [a, b].into_iter().enumerate() {
            let [r, g, b] = lerp3(c, [1.; 3], 0.12 * rx.impact);
            out.g[23 + i] = [r, g, b, 1.];
        }
        // gear::lights converts metres to decimetres. The volume and
        // hardware here both stay in stage metres.
        gear::lights(
            out,
            [
                ([0., 0.5, -0.9, 1.4], [0.35, 0.36, 0.4]),
                ([-0.6, 0.9, 0.6, 1.2], mul(a, 0.8)),
                ([0.6, 0.9, 0.6, 1.2], mul(b, 0.8)),
                ([0., 0.1, -0.3, 0.6], [0.16, 0.18, 0.24]),
            ],
            [0.035; 3],
            mul(a, 0.12),
            mul(b, 0.12),
            0.6,
        );
        let alu = Material([0.52, 0.54, 0.56], 1., 0.32);
        alu.draw(out, 0, Xf::t([0., 6.8, 2.]), [0.; 3]);
        for x in [-6.75, 6.75] {
            alu.draw(out, 1, Xf::tr([x, 3.475, 2.], euler(0., 0., 90.)), [0.; 3]);
        }
        for p in 0..6 {
            let at =
                if p < 4 { [-4.5 + p as f32 * 3., 6.48, 1.9] } else { [if p == 4 { -3. } else { 3. }, 0.12, -0.8] };
            Material([0.035, 0.035, 0.038], 0.3, 0.4).draw(out, 2, Xf::t(at), [0.; 3]);
            for n in 0..6 {
                Material([0.25, 0.25, 0.27], 1., 0.35).draw(
                    out,
                    3,
                    Xf::t(add(at, [-0.15 + n as f32 * 0.06, 0.18, 0.03])),
                    [0.; 3],
                );
            }
            let ap = add(at, [0., 0., -0.212]);
            Material([0.02; 3], 0.2, 0.25).draw(out, 4, Xf::t(ap), mul(add(a, b), 0.75 + gain));
            out.g[26 + p] = [ap[0], ap[1], ap[2], 1.];
            for j in 0..14 {
                let from = aim(old, p, j, beat, spread, scan, rx);
                let to = aim(new, p, j, beat, spread, scan, rx);
                let angle = dot(from, to).clamp(-1., 1.).acos();
                let dir = if angle < 0.001 {
                    to
                } else {
                    norm(add(mul(from, ((1. - t) * angle).sin()), mul(to, (t * angle).sin())))
                };
                let x = (j as f32 / 6.5 - 1.).abs();
                let fade = (1. - rx.calm * (0.3 + 0.65 * x)) * if p >= 4 { 1. - 0.8 * rx.calm } else { 1. };
                out.g[32 + p * 14 + j] = [dir[0], dir[1], dir[2], gain * fade];
            }
        }
    }
}
