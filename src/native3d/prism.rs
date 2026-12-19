//! prism_3d: 96 lasers between truss and floor. Morph endpoints in
//! the cage's local space so the whole formation keeps turning through
//! the change (PrismShow.cs).

use std::f32::consts::TAU;

use super::lit::smooth01;
use super::mesh::{self, MeshData, V3, lerp3};
use super::rx::{ClkAcc, Rx};
use super::show::{Cam, CamRig, Frame, Pal, Show};
use super::stage::{self, BeamStyle, BeatClock, param};
use crate::showparams::ParamDef;

const N: usize = 96;
const HIGH: f32 = 17.0;
const LOW: f32 = 0.4;
const CENTRE: f32 = (HIGH + LOW) * 0.5;
const KICK_LIFT: f32 = 0.18;
const FOV: f32 = 52.0;

// All formations fit this cylinder, including the forest's furthest
// foot (14.25, 10.25). A blend of endpoints stays inside it too.
const RADIUS: f32 = 18.0;

fn min_camera_radius(scale: f32, aspect: f32) -> f32 {
    // Reserve the whole kick in advance. Following the instantaneous
    // bounds would zoom out on the kick and back in during every morph.
    let radius = RADIUS * scale * (1.0 + KICK_LIFT) + 0.15;
    let half_height = (HIGH - LOW) * 0.5 + 0.15;
    let tan_v = (FOV.to_radians() * 0.5).tan() * 0.93;
    let tan_h = tan_v * aspect.max(0.01);
    // Fit the near face vertically and the two tangents horizontally.
    // The eye sits at most 2 m below centre. At 33 m or further the
    // pitch can cost less than a metre of depth at either end.
    let vertical = radius + (half_height + 2.0) / tan_v;
    let horizontal = radius * 1.0_f32.hypot(1.0 / tan_h);
    (vertical.max(horizontal) + 1.0).max(33.0)
}

#[derive(Clone, Copy, Default)]
struct Segment {
    a: V3,
    b: V3,
    colour: V3,
}

fn ring(r: f32, angle: f32, y: f32) -> V3 {
    [angle.cos() * r, y, angle.sin() * r]
}

fn ends(i: usize, form: usize, twist: f32, pinch: f32, clk: f32, swing: f32) -> (V3, V3) {
    let u = i as f32 / N as f32;
    let a = u * TAU;
    let top = ring(15.0, a, HIGH);
    match form {
        // Hourglass and tent.
        0 => (top, ring(15.0, a + twist, LOW)),
        1 => (top, ring(2.0 + 3.0 * pinch, a + twist * 0.5, LOW)),
        2 => {
            // Close the curtain around the rig. Two straight rails
            // projected to one bright diagonal when seen end-on.
            let wave = (clk * 0.2 + 4.0 * a).sin() * (2.0 + 2.5 * pinch);
            (ring(13.0 + wave, a, HIGH), ring(13.0 - wave, a + 0.55 * swing, LOW))
        }
        3 => (ring(14.0, a, HIGH), ring(14.0, a + TAU * 0.5 + 0.35 * (clk * 0.1).sin(), LOW)),
        4 => {
            // Match the first half-turn (+z) to the positive rows.
            // Reversing that correspondence flattens the mid-morph.
            let x = ((i % 12) as f32 / 11.0 * 2.0 - 1.0) * 12.0;
            let z = (1.0 - (i / 12) as f32 / 7.0 * 2.0) * 8.0;
            let amp = 1.5 * (0.5 + pinch);
            let dx = (clk * 0.2 + z * 0.35).sin() * amp;
            let dz = (clk * 0.2 + x * 0.3).cos() * amp;
            ([x, HIGH, z], [x + dx, LOW, z + dz])
        }
        _ => (top, ring(13.5, a * 4.0 + clk * 0.05, LOW)), // braid
    }
}

pub struct Prism {
    rig: CamRig,
    spin: ClkAcc,
    travel: ClkAcc,
    beats: BeatClock,
    form: Option<usize>,
    start: f32,
    from: [Segment; N],
    current: [Segment; N],
    form_bars: f32,
    twist: f32,
    cage: f32,
    spin_amt: f32,
    hue_off: f32,
    haze_amt: f32,
    zoom: f32,
}

impl Default for Prism {
    fn default() -> Self {
        Self {
            rig: CamRig::default(),
            spin: ClkAcc::default(),
            travel: ClkAcc::default(),
            beats: BeatClock::default(),
            form: None,
            start: 0.0,
            from: [Segment::default(); N],
            current: [Segment::default(); N],
            form_bars: 4.0,
            twist: 1.0,
            cage: 1.0,
            spin_amt: 1.0,
            hue_off: 0.0,
            haze_amt: 1.0,
            zoom: 1.0,
        }
    }
}

impl Show for Prism {
    fn shader(&self) -> &'static str {
        "stage.wgsl"
    }

    fn build(&mut self) -> Vec<MeshData> {
        vec![mesh::plane(110.0, 30.0)]
    }

    fn params(&self) -> Vec<ParamDef> {
        vec![
            param("formbars", "Formation bars", 1.0, 16.0, 4.0),
            param("twist", "Twist", 0.3, 2.0, 1.0),
            param("cage", "Cage size", 0.5, 1.6, 1.0),
            param("spinamt", "Spin", 0.0, 3.0, 1.0),
            param("hueoff", "Colour", 0.0, 1.0, 0.0),
            param("hazeamt", "Haze", 0.0, 3.0, 1.0),
            param("zoom", "Camera distance", 0.5, 2.0, 1.0),
        ]
    }

    fn set_params(&mut self, v: &[f32]) {
        if let [form_bars, twist, cage, spin_amt, hue_off, haze_amt, zoom] = *v {
            self.form_bars = form_bars;
            self.twist = twist;
            self.cage = cage;
            self.spin_amt = spin_amt;
            self.hue_off = hue_off;
            self.haze_amt = haze_amt;
            self.zoom = zoom;
        }
    }

    fn cut_in(&mut self) {
        self.rig.snap();
        self.beats = BeatClock::default();
        self.form = None;
    }

    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame) {
        let (tn, imp) = (rx.tension, rx.impact);
        let b = rx.cam_beat;
        let swing = (b * (TAU / 128.0)).sin();
        // The build contracts the cage to 35% of its width. Keep the
        // push small enough that the contraction still reads on screen.
        let size = (1.0 - 0.65 * tn) * (1.0 + 0.6 * imp) * self.cage;
        let scale = size * (1.0 + KICK_LIFT * rx.kick);
        let r = 47.0 - 5.0 * tn + (b * (TAU / 64.0)).sin() * 2.0;
        let y = CENTRE - 1.3 + (b * (TAU / 48.0)).sin() * 0.7;
        let want = [swing.sin() * r, y, -swing.cos() * r];
        let ([x, y, z], look) = self.rig.step(want, [0.0, CENTRE, 0.0], dt, 0.8);
        let zoom = self.zoom.max(min_camera_radius(size, out.aspect) / x.hypot(z).max(0.001));
        out.cam = Cam { pos: [x * zoom, y, z * zoom], look, fov: FOV };

        let beat = self.beats.step(rx.beat_s);
        let span = 4.0 * self.form_bars.round().max(1.0);
        let form = ((beat / span).floor() as i32).rem_euclid(6) as usize;
        if self.form != Some(form) {
            // On air, start at the pose actually on screen, including
            // mid-morph knob edits. A cut-in goes straight to its own pose.
            self.from = self.current;
            self.start = if self.form.is_none() { beat - 1.0 } else { beat };
            self.form = Some(form);
        }
        let morph = smooth01(beat - self.start);
        let clk = self.travel.step(rx.clk, 1.0);
        let phrase = beat * (TAU / 64.0);
        let ph = (phrase * 2.0).sin();
        let pinch = (rx.bass_slow + 0.4 * rx.mid_fast).clamp(0.0, 1.0);
        let twist = (1.1 + 0.9 * pinch + 0.5 * rx.bass_fast + 0.35 * ph + 0.8 * imp) * self.twist;
        let hue = self.hue_off + 0.1 * form as f32 + 0.03 * phrase.sin();
        for i in 0..N {
            let (a, b) = ends(i, form, twist, pinch, clk, ph);
            let col = pal.hue(hue + i as f32 / N as f32 * 0.55);
            let from = self.from[i];
            let a = lerp3(from.a, a, morph);
            let b = lerp3(from.b, b, morph);
            self.current[i] = Segment { a, b, colour: lerp3(from.colour, col, morph) };
        }

        let yaw = self.spin.step(rx.clk, self.spin_amt) * 0.012 + 1.1 * self.spin_amt * phrase.sin();
        let (s, c) = yaw.sin_cos();
        let place = |[x, y, z]: V3| [(c * x + s * z) * scale, y, (c * z - s * x) * scale];
        let drama = (1.0 - 0.5 * tn) * (1.0 + 1.6 * imp);
        let intensity = (1.0 - 0.7 * rx.calm) * drama * (0.7 + 0.4 * rx.bass_slow) * (0.6 + 0.6 * rx.intensity);
        let style = BeamStyle { smoke: 0.6, ..BeamStyle::default() };
        for seg in &self.current {
            stage::beam(out, place(seg.a), place(seg.b), 0.035, seg.colour, intensity, style);
        }
        out.mirror_floor(0.0, 140.0, 0.3);
        stage::haze(out, rx, pal, 0, [
            ([0.0, 9.0, 16.0], 0.0, 0.10 * self.haze_amt),
            ([0.0, 9.0, 2.0], 0.17, 0.07 * self.haze_amt),
            ([0.0, 9.0, -14.0], 0.34, 0.05 * self.haze_amt),
        ]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_six_morphs_have_depth_and_fit_at_full_extension() {
        let mut show = Prism { zoom: 0.5, cage: 1.6, twist: 2.0, ..Prism::default() };
        let mut rx = Rx::default();
        rx.bass_slow = 1.0;
        rx.bass_fast = 1.0;
        rx.impact = 1.0;
        rx.kick = 1.0;
        let pal = Pal(vec![[1.0; 3]; 8]);
        let mut f = Frame::default();
        for aspect in [16.0 / 9.0, 1.0, 9.0 / 16.0] {
            f.aspect = aspect;
            show.cut_in();
            for block in 0..=6 {
                for step in 0..=16 {
                    f.begin();
                    rx.beat_s = (block * 16) as f32 + step as f32 / 16.0;
                    rx.cam_beat = rx.beat_s;
                    rx.clk = rx.beat_s;
                    show.frame(&rx, &pal, 1.0 / 32.0, &mut f);
                    let cam = f.cam;
                    let vp = super::super::pass::view_proj(cam.pos, cam.look, cam.fov, aspect);
                    for beam in &f.beams {
                        for p in [beam.start, beam.end] {
                            let clip = |i: usize| vp[0][i] * p[0] + vp[1][i] * p[1] + vp[2][i] * p[2] + vp[3][i];
                            assert!(clip(0).abs().max(clip(1).abs()) < 0.94 * clip(3));
                        }
                    }
                    for seg in &show.current {
                        for p in [seg.a, seg.b] {
                            assert!(p[0].hypot(p[2]) <= RADIUS);
                        }
                    }
                    // A diagonal sheet can have a large axis-aligned
                    // bounding box. Check the spread from every side.
                    for k in 0..16 {
                        let (s, c) = (k as f32 * TAU / 32.0).sin_cos();
                        let mut lo = f32::INFINITY;
                        let mut hi = f32::NEG_INFINITY;
                        for seg in &show.current {
                            let u = seg.a[0] * c + seg.a[2] * s;
                            lo = lo.min(u);
                            hi = hi.max(u);
                        }
                        assert!(hi - lo > 12.0, "block {block}, step {step}, angle {k}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_wrapped_beat_continues_the_six_forms_with_a_one_beat_morph() {
        let mut prism = Prism::default();
        let mut rx = Rx::default();
        rx.cam_beat = 0.0;
        let pal = Pal(vec![[1.0; 3]; 8]);
        let mut f = Frame::default();
        // Block 255 is the double cone. Block 256 is the forest, even
        // though the tracker now reports beat zero.
        for (beat, x) in [(4095.75, 14.0), (0.0, 14.0), (0.5, 1.0), (1.0, -12.0)] {
            f.begin();
            rx.beat_s = beat;
            prism.frame(&rx, &pal, 1.0 / 60.0, &mut f);
            assert!((prism.current[0].a[0] - x).abs() < 1e-4);
        }
        prism.cut_in();
        f.begin();
        prism.frame(&rx, &pal, 1.0 / 60.0, &mut f);
        assert_eq!(prism.current[0].a[0], 15.0);
    }
}
