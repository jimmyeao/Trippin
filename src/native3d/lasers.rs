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

#[derive(Clone, Copy)]
struct Fan {
    base: f32,
    kick: f32,
    scan: f32,
}
impl Fan {
    fn multiplier(self) -> f32 {
        1. + 0.25 * self.kick
    }
    fn spread(self) -> f32 {
        self.base * self.multiplier()
    }
}

fn aim(k: usize, p: usize, j: usize, beat: f32, fan: Fan, rx: &Rx) -> V3 {
    let floor = p >= 4;
    let x = j as f32 / 6.5 - 1.;
    let px = (p % 4) as f32 / 1.5 - 1.;
    let sp = fan.spread();
    let scan = fan.scan;
    // From the audience a flat fan can just slide along its own sheet.
    // Open it in elevation too. Opposite banks hinge opposite ways,
    // keeping the centre of each scan on its programmed path.
    let bank = if p % 2 == 0 { 1. } else { -1. };
    let arc = |a: f32, el: f32| [a.sin(), el + bank * x * 0.16 * fan.kick, -a.cos()];
    // Open the two tiers of cones away from one another as they expand.
    // That carries the whole ring even when the tips are already spinning.
    let lift = fan.kick * if floor { -0.085 } else { 0.085 };
    let phase = beat * TAU;
    let angle = j as f32 * TAU / 14.;
    let d = match k {
        1 => {
            let a = angle + phase * 0.25 * if p % 2 == 0 { 1. } else { -1. };
            let axis = norm([-px * 0.15 + scan, (if floor { 0.25 } else { -0.18 }) + lift, -1.]);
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
        3 => arc(-px * 0.5 * fan.base + x * 0.18 * sp, if floor { 0.4 } else { -0.2 + 0.05 * x }),
        4 => {
            let sweep = 0.7 * (phase * 0.125 + p as f32 * 0.4).sin() * fan.base;
            arc(x * 0.22 * sp + sweep + scan, if floor { 0.3 } else { -0.12 })
        }
        5 => {
            let a = angle + p as f32 * 0.7 + phase / 128.;
            [a.cos() * 0.55 * sp, a.sin() * 0.385 * sp + lift + if floor { 0.3 } else { -0.1 }, -1.]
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
    trace: Option<LaserTrace>,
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
            trace: matches!(std::env::var("TRIPPIN_LASERS_DEBUG").as_deref(), Ok("1")).then(LaserTrace::default),
        }
    }
}
// A single sample each second can miss every transient on a 120 BPM
// track. Track the whole interval, including the final rays sent to WGSL.
#[derive(Default)]
struct LaserTrace {
    elapsed: f32,
    samples: u32,
    onsets: u32,
    peak: f32,
    min: f32,
    max: f32,
    last: Option<V3>,
    motion: f32,
    onset_motion: f32,
}
impl LaserTrace {
    fn record(&mut self, dt: f32, rx: &Rx, formation: usize, spread: f32, out: &Frame) {
        let [x, y, z, _] = out.g[45];
        let ray = [x, y, z];
        if let Some(prev) = self.last.replace(ray) {
            let step = dot(ray, prev).clamp(-1., 1.).acos().to_degrees();
            self.motion = self.motion.max(step);
            if rx.kick_onset {
                self.onset_motion = self.onset_motion.max(step);
            }
        }
        self.elapsed += dt;
        self.min = if self.samples == 0 { spread } else { self.min.min(spread) };
        self.max = self.max.max(spread);
        self.peak = self.peak.max(rx.kick);
        self.onsets += rx.kick_onset as u32;
        self.samples += 1;
        if self.elapsed >= 1. - 1e-5 {
            eprintln!(
                "lasers beat={:.2} formation={formation} kick={:.3} peak={:.3} onsets={} spread={spread:.3} range={:.3}..{:.3} max_ray_step_deg={:.2} onset_step_deg={:.2} frames={}",
                rx.beat_s,
                rx.kick,
                self.peak,
                self.onsets,
                self.min,
                self.max,
                self.motion,
                self.onset_motion,
                self.samples
            );
            *self = Self { elapsed: (self.elapsed - 1.).max(0.), last: self.last, ..Default::default() };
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
        if let Some(trace) = &mut self.trace {
            *trace = LaserTrace::default();
        }
    }
    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        let [beams, spread, haze, hue, drift] = self.k;
        let beat = self.clock.step(rx.beat_s);
        let scan = self.scan.step(rx.kick_onset, dt);
        // Separate the slow aperture from the 32 ms throw. Keep a direct
        // response to eased kicks below the onset detector's threshold.
        let fan = Fan {
            base: spread * (0.8 + 0.35 * rx.bass_slow),
            kick: self.stroke.step(rx, dt).max(rx.kick.powf(2.4)),
            scan,
        };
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
            2 => ([1. + sw, 1.2, -14.], [0., 4.2, 0.]),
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
        out.g[1] = [sheet, beam, close, 0.];
        out.g[2] = [fan.multiplier(), scan, fan.spread(), new as f32];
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
                let from = aim(old, p, j, beat, fan, rx);
                let to = aim(new, p, j, beat, fan, rx);
                let angle = dot(from, to).clamp(-1., 1.).acos();
                let dir = if angle < 0.001 {
                    to
                } else {
                    norm(add(mul(from, ((1. - t) * angle).sin()), mul(to, (t * angle).sin())))
                };
                let x = (j as f32 / 6.5 - 1.).abs();
                let fade = (1. - rx.calm * (0.3 + 0.65 * x)) * if p >= 4 { 1. - 0.8 * rx.calm } else { 1. };
                // Leave a pair in front of the chorus. Apply to the
                // volume as well as the cores or dim rays still fill the air.
                let lead = match p {
                    1 | 2 => 1.0,
                    0 | 3 => 0.55,
                    _ => 0.33,
                };
                out.g[32 + p * 14 + j] = [dir[0], dir[1], dir[2], gain * fade * lead];
            }
        }
        if let Some(trace) = &mut self.trace {
            trace.record(dt, rx, new, fan.spread(), out);
        }
    }
}
