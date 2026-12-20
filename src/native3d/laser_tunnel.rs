//! One scanner in a black room. The scan determines where a ray enters
//! the light. The air moving through it determines what the eye sees.
use super::{
    gear::{self, Material},
    lit::smooth01,
    mesh::{MeshData, V3, add, lerp3, mul, rounded_box, sphere},
    private::{Factory, Mode, Passes},
    rx::Rx,
    scenery::clock_delta,
    show::{Cam, Frame, Geometry, Pal, Show},
    xf::Xf,
};
use std::f32::consts::{PI, TAU};

const SOURCE: V3 = [0., 5., 1.5];
const REACH: f32 = 32.;
// Every corner, including the inner corners of the star, lies on a
// sample. Share the seam vertex by wrapping its index in the shader.
const SIDES: usize = 240;
const STEPS: usize = 96;
const SPEED: f32 = 44.;

pub(super) fn build(skin: &Factory<'_>, p: &mut Passes, s: &crate::gfx::Statics) {
    use wgpu::BindingResource::{Sampler, TextureView as T};
    let vol = skin.texture("tunnel smoke and flow", [96, 64, 120], wgpu::TextureUsages::STORAGE_BINDING);
    let clamp = skin.linear();
    p.steps.push(skin.step(
        "smoke",
        &[skin.frame(), (2, T(&s.noise3_view)), (3, Sampler(&s.repeat)), (4, T(&vol))],
        [24, 16, 30],
    ));
    let air = [skin.frame(), (2, T(&s.noise3_view)), (3, Sampler(&s.repeat)), (5, T(&vol)), (6, Sampler(&clamp))];
    // Four possible entry faces per cell. Every second polar sample
    // still lands on every corner, with <2 mm sag at a 5 m radius.
    p.layers.push(skin.layer("vs_sheet", "fs_sheet", Mode::Add, &air, (24 * (SIDES / 2) * STEPS) as u32, 2));
    p.layers.push(skin.layer("vs_flare", "fs_flare", Mode::Add, &[skin.frame()], 6, 1));
}

// Intersect a polar spoke with the straight chord between consecutive
// corners. Using a common angle keeps even a star-to-triangle morph
// single valued and leaves the inner outline strictly inside the outer.
fn outline(sides: usize, theta: f32) -> f32 {
    if sides == 0 {
        return 1.;
    }
    let start = if sides == 4 { PI * 0.25 } else { PI * 0.5 };
    let arc = TAU / sides as f32;
    let sector = (theta - start).rem_euclid(TAU) / arc;
    let a = arc * sector.fract();
    let (r, s) = match sides {
        10 if sector.floor() as usize % 2 == 0 => (1.26, 0.63),
        10 => (0.63, 1.26),
        3 => (1.29, 1.29),
        4 => (1.15, 1.15),
        _ => (1.06, 1.06),
    };
    r * s * arc.sin() / (s * (arc - a).sin() + r * a.sin())
}

// Eight four-bar blocks divide the tracker wrap. The second outline
// dissolves over the same beat as the corners change.
const ORDER: [(usize, f32); 8] = [(0, 0.), (4, 0.), (6, 1.), (3, 0.), (0, 1.), (10, 0.), (4, 1.), (6, 0.)];

fn cue(beat: f32) -> (usize, usize, f32) {
    let i = ((beat / 16.).floor() as i32).rem_euclid(8) as usize;
    ((i + 7) % 8, i, smooth01(beat.rem_euclid(16.)))
}

// Add or remove one diode at a time. Even midway through a change
// there's a full-power channel and a completely dark channel.
fn laser_colour(beat: f32, inner: bool, axial: bool) -> V3 {
    const GREEN: V3 = [0., 1., 0.];
    const CYAN: V3 = [0., 1., 1.];
    const BLUE: V3 = [0., 0., 1.];
    const MAGENTA: V3 = [1., 0., 1.];
    const RED: V3 = [1., 0., 0.];
    const YELLOW: V3 = [1., 1., 0.];
    // Looking down the tube the two walls overlap in projection. Keep
    // a different dominant diode on the inner scan, even on the red cue.
    let wheel = if inner && axial {
        [MAGENTA, RED, MAGENTA, BLUE, CYAN, BLUE, MAGENTA, RED]
    } else if inner {
        [YELLOW, GREEN, CYAN, BLUE, MAGENTA, BLUE, CYAN, GREEN]
    } else {
        [GREEN, CYAN, BLUE, MAGENTA, RED, MAGENTA, BLUE, CYAN]
    };
    let (prev, next, t) = cue(beat);
    lerp3(wheel[prev], wheel[next], t)
}

fn formation(beat: f32, calm: f32, impact: f32, g: &mut [[f32; 4]]) -> f32 {
    let (prev, i, t) = cue(beat);
    let (from, old_pair) = ORDER[prev];
    let (to, new_pair) = ORDER[i];
    for j in 0..SIDES {
        let theta = j as f32 * TAU / SIDES as f32;
        let r = (1. - t) * outline(from, theta) + t * outline(to, theta);
        g[26 + j / 4][j % 4] = r + calm * (1. - r);
    }
    let pair = old_pair + t * (new_pair - old_pair);
    (pair + (1. - pair) * smooth01(impact * 1.6)) * (1. - calm)
}

#[derive(Default)]
pub struct LaserTunnel {
    prev: Option<f32>,
    angle: f32,
    travel: f32,
    // The pulse detector's 120 ms refractory time leaves room for
    // every wave to reach the back wall before its slot is reused.
    ages: [Option<f32>; 8],
    knobs: Option<[f32; 5]>,
}

impl LaserTunnel {
    fn section(&mut self, rx: &Rx, dt: f32, slope: f32, g: &mut [[f32; 4]]) {
        if rx.kick_onset {
            self.ages.rotate_right(1);
            self.ages[0] = Some(0.);
        }
        // Share the continuous crest position with the smoke integrator.
        for (i, slot) in self.ages.iter_mut().enumerate() {
            *slot = slot.map(|a| a + dt).filter(|&age| age < 0.85);
            let age = slot.unwrap_or(1.);
            let envelope = smooth01(age / 0.045) * (1. - smooth01((age - 0.66) / 0.19)) * (1. - rx.calm);
            g[111 + i / 4][i % 4] = SPEED * age;
            g[113 + i / 4][i % 4] = envelope;
        }
        for j in 0..=STEPS {
            let z = REACH * j as f32 / STEPS as f32;
            let mut bulge = 0.0_f32;
            for i in 0..self.ages.len() {
                let amp = g[113 + i / 4][i % 4];
                if amp > 0. {
                    let x = (z - g[111 + i / 4][i % 4]) / 1.25;
                    bulge = bulge.max(amp * (-x * x).exp());
                }
            }
            g[86 + j / 4][j % 4] = slope * z * (1. + 0.15 * bulge);
        }
    }
}

impl Show for LaserTunnel {
    fn shader(&self) -> &'static str {
        "lasers.wgsl"
    }
    fn geometry(&self) -> Geometry {
        Geometry::Instanced
    }
    fn build(&mut self) -> Vec<MeshData> {
        // The floor used to terminate the march across the lower part
        // of the axial shot. Only the projector belongs in its depth map.
        vec![rounded_box([0.68, 0.38, 0.64], 0.04, 3), sphere(0.068, 24, 16)]
    }
    fn params(&self) -> Vec<crate::showparams::ParamDef> {
        use super::stage::param;
        vec![
            param("spread", "Opening", 0.6, 1.35, 1.),
            param("hazeAmt", "Smoke", 0., 1.6, 1.),
            param("spin", "Rotation", 0., 2., 1.),
            param("power", "Laser power", 0.2, 2., 1.),
            param("laserColours", "Laser colours", 0., 1., 1.),
        ]
    }
    fn set_params(&mut self, v: &[f32]) {
        let mut knobs = [1.; 5];
        for (k, value) in knobs.iter_mut().zip(v) {
            *k = *value;
        }
        self.knobs = Some(knobs);
    }
    fn cut_in(&mut self) {
        self.prev = None;
        self.ages = [None; 8];
    }
    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        let [spread, smoke, spin, power, laser] = self.knobs.unwrap_or([1.; 5]);
        let delta = clock_delta(&mut self.prev, rx.clk);
        let phrase = rx.beat_s * TAU / 64.;
        let live = 1. - rx.calm;
        // Rx already applies the 12/s attack to the director's impact.
        let build = rx.tension * (1. - rx.impact);
        let speed = (0.125 + 0.21 * build) * (0.14 + 0.86 * live);
        self.angle = (self.angle + delta * speed * spin * (phrase + 0.65).sin()).rem_euclid(TAU);
        self.travel += delta * (0.48 + 0.52 * live);
        let t = self.travel;
        let sway = (t * 0.105).sin();
        // Cut away from the axis between morphs so a complete change of
        // outline is visible from a single seat. No cross-room dolly.
        let shot = ((rx.beat_s + 8.) / 32.).floor().rem_euclid(4.) as i32;
        let axial = matches!(shot, 0 | 2);
        out.cam = match shot {
            1 => Cam { pos: [11.5 + 0.7 * sway, 3.5, -10.5 + sway], look: [0., 4.7, -6.5], fov: 57. },
            3 => Cam { pos: [1.7 * sway, 1.9, -6.9 + 0.5 * sway], look: [0., 5.1, -1.4], fov: 66. },
            _ => Cam {
                pos: [0.72 * sway, 4.6 + 0.32 * (0.081 * t).sin(), -16. + 1.35 * (0.064 * t).sin()],
                look: SOURCE,
                fov: 64.,
            },
        };
        let nested = formation(rx.beat_s, rx.calm, rx.impact, &mut out.g);
        let opening = 0.29 + 0.115 * rx.impact - 0.072 * build;
        let slope = opening * (1. + 0.10 * rx.bass_fast) * spread;
        self.section(rx, dt, slope, &mut out.g);
        let (sin, cos) = self.angle.sin_cos();
        let drift = if axial { 0.30 * t } else { t };
        out.g[0] = [0.32 * drift, 0.19 * drift, -0.43 * drift, smoke];
        out.g[1] = [cos, sin, t, rx.calm];
        out.g[2] = [nested, power * (0.62 + 0.38 * live), 3., 6.];
        out.g[3] = [SOURCE[0], SOURCE[1], SOURCE[2], REACH];

        // The apparent slope of a section is opening * z / (eye.z - z).
        // Aim the brightest smoke at ~80% of the half-height at 64 degrees.
        // Partially follow wide openings without cancelling bass or kicks.
        let rim = if axial { 1.68 * (0.30 / (opening * spread)).sqrt() } else { 0. };
        out.g[25] = [rim, 0., 0., 0.];
        let hue = 0.49 + 0.31 * (0.034 * t).sin();
        let colour = |h, inner| lerp3(pal.hue(h).map(|x| x * x), laser_colour(rx.beat_s, inner, axial), laser);
        let a = colour(hue - 0.14, false);
        let b = colour(hue + 0.16, true);
        for (i, [r, g, b]) in [a, b].into_iter().enumerate() {
            out.g[23 + i] = [r, g, b, 1.];
        }
        gear::lights(
            out,
            [
                ([0., 0.53, 0.06, 0.17], mul(a, 0.25)),
                ([0.45, 0.62, 0.22, 0.3], mul(b, 0.14)),
                ([-0.45, 0.62, 0.22, 0.3], mul(a, 0.14)),
                ([0., 0.8, 0.18, 0.28], [0.06; 3]),
            ],
            [0.012; 3],
            mul(a, 0.075),
            mul(b, 0.075),
            0.4,
        );
        let metal = Material([0.25; 3], 1., 0.33);
        Material([0.033; 3], 0.4, 0.35).draw(out, 0, Xf::t(add(SOURCE, [0., 0., 0.34])), [0.; 3]);
        metal.draw(out, 1, Xf::t(SOURCE), mul(a, 6. * power));
    }
}

#[cfg(test)]
mod tests {
    use super::super::mesh::{len, sub};
    use super::super::show::GLOBALS;
    use super::*;

    #[test]
    fn laser_colours_hold_saturation_through_cues_and_override_warm_palettes() {
        for step in 0..=512 {
            for (inner, axial) in [(false, false), (true, false), (true, true)] {
                let c = laser_colour(step as f32 * 0.25, inner, axial);
                assert!(c.contains(&0.) && c.contains(&1.));
            }
        }
        let mut show = LaserTunnel::default();
        let mut rx = Rx::default();
        rx.beat_s = 2.;
        let warm = Pal(vec![[1., 0.5, 0.25]; 8]);
        let mut f = Frame::default();
        show.set_params(&[1.; 4]); // A saved show without the new control.
        show.frame(&rx, &warm, 1. / 60., &mut f);
        assert_eq!(f.g[23], [0., 1., 0., 1.]);
        show.set_params(&[1., 1., 1., 1., 0.]);
        f.begin();
        show.frame(&rx, &warm, 1. / 60., &mut f);
        assert_eq!(f.g[23], [1., 0.25, 0.0625, 1.]);
    }

    #[test]
    fn only_the_axial_cuts_slow_the_smoke_and_separate_the_scans() {
        let mut show = LaserTunnel::default();
        let mut rx = Rx::default();
        let mut out = Frame::default();
        let pal = Pal(vec![[1.; 3]; 8]);
        for beat in [2., 24., 56., 66., 88., 98., 120.] {
            rx.beat_s = beat;
            rx.clk += 0.25;
            out.begin();
            show.frame(&rx, &pal, 1. / 60., &mut out);
            let axial = out.cam.look == SOURCE;
            let t = out.g[1][2];
            let drift = if axial { 0.30 * t } else { t };
            assert_eq!(out.g[0], [0.32 * drift, 0.19 * drift, -0.43 * drift, 1.]);
            if axial {
                let height = 0.29 * out.g[25][0] / (out.cam.fov.to_radians() * 0.5).tan();
                assert!((0.75..0.85).contains(&height));
            } else {
                assert_eq!(out.g[25][0], 0.);
            }
            if beat == 66. {
                assert_eq!(out.g[2][0], 1.);
                assert_eq!(out.g[23], [1., 0., 0., 1.]);
                assert_eq!(out.g[24], [0., 1., 1., 1.]);
            }
            if beat == 98. {
                assert_eq!(out.g[23], [0., 0., 1., 1.]);
                assert_eq!(out.g[24], [0., 1., 1., 1.]);
            }
        }
    }

    #[test]
    fn inner_wall_stays_open_at_the_narrowest_setting() {
        let mut show = LaserTunnel::default();
        show.set_params(&[0.6, 1., 1., 1., 1.]);
        let mut rx = Rx::default();
        rx.tension = 1.;
        let mut f = Frame::default();
        show.frame(&rx, &Pal(vec![[1.; 3]; 8]), 1. / 60., &mut f);
        // The first cell starts 25 cm from the aperture. Its inner
        // boundary must never cross the axis, even during a build.
        let start = f.g[86][1] * 0.25 / (REACH / STEPS as f32);
        assert!(start * 0.63 > 0.019);
    }

    #[test]
    fn closed_outline_morphs_over_one_beat_even_at_wrap() {
        let sample = |beat| {
            let mut g = [[0.; 4]; GLOBALS];
            let nested = formation(beat, 0., 0., &mut g);
            let mut radii = g[26..86].iter().flatten().copied().collect::<Vec<_>>();
            radii.push(nested);
            radii
        };
        for i in 0..8 {
            let b = i as f32 * 16.;
            let before = sample(if i == 0 { 4095.99 } else { b - 0.01 });
            assert_eq!(before, sample(b));
            let just_after = sample(b + 0.01);
            let mid = sample(b + 0.5);
            let end = sample(b + 1.);
            assert_ne!(before, end);
            assert_eq!(end, sample(b + 15.));
            for j in 0..=SIDES {
                assert!((just_after[j] - before[j]).abs() < 0.001);
                assert!((mid[j] - (before[j] + end[j]) * 0.5).abs() < 1e-5);
                if j < SIDES {
                    assert!((0.6..1.31).contains(&mid[j]));
                }
            }
        }
    }

    #[test]
    fn sheet_fades_to_zero_near_the_lens_on_every_shot() {
        let mut show = LaserTunnel::default();
        let mut rx = Rx::default();
        let mut out = Frame::default();
        let pal = Pal(vec![[1.; 3]; 8]);
        for beat in [2., 34., 66., 98.] {
            show.cut_in();
            rx.beat_s = beat;
            out.begin();
            show.frame(&rx, &pal, 1. / 60., &mut out);
            // Evaluate fs_sheet's smoothstep with the uploaded thresholds.
            let [_, _, near, far] = out.g[2];
            let visibility = |p| smooth01((len(sub(p, out.cam.pos)) - near) / (far - near));
            assert_eq!(visibility(out.cam.pos), 0.);
            assert_eq!(visibility(add(out.cam.pos, [0., 0., 3.])), 0.);
            assert_eq!(visibility(add(out.cam.pos, [4.5, 0., 0.])), 0.5);
            assert_eq!(visibility(SOURCE), 1.);
            assert!(len(sub(out.cam.pos, SOURCE)) > 8.);
            assert!(out.beams.is_empty());
            if beat == 98. {
                // On the low cut the lower face of the square crosses
                // the sight line. Check a vertex on it at lens depth.
                let j = SIDES * 3 / 4;
                let k = ((SOURCE[2] - out.cam.pos[2]) * STEPS as f32 / REACH).round() as usize;
                let radius = out.g[26 + j / 4][j % 4] * out.g[86 + k / 4][k % 4];
                let p = add(SOURCE, [0., -radius, -REACH * k as f32 / STEPS as f32]);
                assert_eq!(visibility(p), 0.);
            }
        }
    }

    #[test]
    fn bass_breathes_ten_percent_with_only_the_projector_in_depth() {
        let mut show = LaserTunnel::default();
        let meshes = show.build();
        let mut rx = Rx::default();
        let mut out = Frame::default();
        let pal = Pal(vec![[1.; 3]; 8]);
        let mut radius = |bass| {
            rx.bass_fast = bass;
            out.begin();
            show.frame(&rx, &pal, 1. / 60., &mut out);
            assert!(out.floor.is_none());
            for d in &out.draws {
                for v in &meshes[d.mesh].verts {
                    assert!(len(sub(d.xf.point(v.pos), SOURCE)) < 1.);
                }
            }
            out.g[86 + STEPS / 4][STEPS % 4]
        };
        let rest = radius(0.);
        assert!(rest > 0. && (radius(1.) / rest - 1.10).abs() < 1e-5);
    }

    #[test]
    fn kick_travels_down_the_skin_and_calm_leaves_one_circle() {
        let mut show = LaserTunnel::default();
        let mut rx = Rx::default();
        let mut g = [[0.; 4]; GLOBALS];
        rx.kick_onset = true;
        for step in 1..=30 {
            show.section(&rx, 1. / 60., 0.3, &mut g);
            rx.kick_onset = false;
            if step == 1 {
                assert!(g[113][0] > 0. && g[113][0] < 1.);
            }
            if step == 10 || step == 30 {
                // Remove the linear cone taper to find the crest in metres.
                let crest = (1..=STEPS)
                    .max_by(|&a, &b| {
                        let slope = |j: usize| g[86 + j / 4][j % 4] / j as f32;
                        slope(a).total_cmp(&slope(b))
                    })
                    .unwrap();
                let z = crest as f32 * REACH / STEPS as f32;
                assert!((z - 44. * step as f32 / 60.).abs() < 0.2);
                assert!((g[111][0] - z).abs() < 0.2 && g[113][0] == 1.);
                let radius = g[86 + crest / 4][crest % 4];
                assert!((radius / (0.3 * z) - 1.15).abs() < 0.003);
            }
        }
        show.cut_in();
        show.section(&rx, 1. / 60., 0.3, &mut g);
        assert_eq!(g[113..115], [[0.; 4]; 2]);
        assert_eq!(formation(18., 0., 0.8, &mut g), 1.);
        assert_eq!(formation(34., 1., 0.8, &mut g), 0.);
        assert!(g[26..86].iter().flatten().all(|&r| (r - 1.).abs() < 1e-6));
    }
}
