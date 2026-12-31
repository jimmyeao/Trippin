//! Kit's light bars, glow sprites and wet stage. A beam here is a
//! billboard, cheap enough for a whole display. Lit::beam still draws
//! the volume inside a gobo projector's cone.

use std::f32::consts::TAU;

use super::lit::smooth01;
use super::mesh::{V3, add, len, mul, sub};
use super::rx::Rx;
use super::show::{Cam, CamRig, Draw, Frame, Pal};
use crate::showparams::ParamDef;

pub const MAX_BEAMS: usize = 4096;
pub const MAX_GLOWS: usize = 8192;

#[derive(Clone, Copy)]
pub struct BeamStyle {
    /// Extra width per metre of travel.
    pub spread: f32,
    pub core: f32,
    pub smoke: f32,
    /// Where along the segment the light starts fading.
    pub fade: f32,
    pub hot: f32,
}

impl Default for BeamStyle {
    fn default() -> Self {
        Self { spread: 0.0, core: 40.0, smoke: 0.55, fade: 0.98, hot: 0.2 }
    }
}

// Storage buffer layouts in effects.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Beam {
    pub start: [f32; 4],
    pub end: [f32; 4],
    pub colour: [f32; 4],
    pub shape: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Glow {
    pub centre: [f32; 4],
    pub colour: [f32; 4],
}

#[derive(Clone, Copy)]
pub(super) struct Floor {
    pub y: f32,
    pub fog: f32,
    pub gain: f32,
    /// Optional wet slab tint in linear RGB and pool of light strength.
    pub concrete: [f32; 4],
    pub draws: usize,
    pub beams: usize,
    pub glows: usize,
}

pub fn param(id: &str, label: &str, min: f32, max: f32, default: f32) -> ParamDef {
    ParamDef { id: id.into(), label: label.into(), min, max, default }
}

/// stage.wgsl reserves g[3] for the air and g[4..12] for the palette.
pub fn haze<const N: usize>(out: &mut Frame, rx: &Rx, pal: &Pal, mesh: usize, layers: [(V3, f32, f32); N]) {
    let density = (1.0 + 0.8 * rx.tension + 0.8 * rx.impact) * (0.4 + 0.6 * rx.energy);
    out.g[3] = [rx.flow, density, 0.0, 0.0];
    for i in 0..8 {
        let [r, g, b] = pal.0.get(i).copied().unwrap_or([1.0; 3]);
        out.g[4 + i] = [r, g, b, 1.0];
    }
    for (mut pos, hue, strength) in layers {
        // The orbit can swing as far round as the front sheet at z=-14.
        // Keep the smoke in front of the lens throughout the arc.
        pos[2] = pos[2].max(out.cam.pos[2] + 6.0);
        out.draws.push(Draw { add: true, ..Draw::at(mesh, pos, [0.0, hue, strength, 0.0]) });
    }
}

/// KitShow.Env's two sheets, after any reflections.
pub fn env(out: &mut Frame, rx: &Rx, pal: &Pal, mesh: usize, density: f32) {
    haze(out, rx, pal, mesh, [
        ([0.0, 10.0, 14.0], 0.15, density),
        ([0.0, 10.0, -14.0], 0.4, density * 0.7),
    ]);
}

/// Use the closest point in plan view, including the middle of a tilted
/// laser. The whole segment fades together as it approaches the lens.
pub fn beam(out: &mut Frame, a: V3, b: V3, width: f32, colour: V3, intensity: f32, style: BeamStyle) {
    out.beam(a, b, width, colour, intensity * beam_fade(out.cam.pos, a, b), style);
}

pub fn beam_fade(eye: V3, a: V3, b: V3) -> f32 {
    let [x, _, z] = sub(eye, a);
    let [dx, _, dz] = sub(b, a);
    let t = ((x * dx + z * dz) / (dx * dx + dz * dz).max(1e-8)).clamp(0.0, 1.0);
    let dist = (x - dx * t).hypot(z - dz * t);
    smooth01((dist - 5.0) / 9.0)
}

/// Four poses, each easing into the next over four bars. Use the continuous
/// bar-aligned clock so the blend survives a beat correction or a 4096 wrap.
pub fn formation(beat: f32) -> [f32; 4] {
    let phase = (beat / 16.0).rem_euclid(4.0);
    let i = phase as usize % 4;
    let blend = smooth01(phase.fract());
    let mut weights = [0.0; 4];
    weights[i] = 1.0 - blend;
    weights[(i + 1) % 4] = blend;
    weights
}

/// Kit's orbit target. The camera clock already includes Speed.
pub fn kit_pose(rx: &Rx, radius: f32, height: f32, swing: f32, push: f32) -> V3 {
    let a = (rx.cam_beat * (TAU / 128.0)).sin() * swing;
    let r = radius * (1.0 - push * rx.tension + 0.06 * (rx.beat_s * (TAU / 64.0)).sin());
    let y = height * (1.0 + 0.12 * (rx.cam_beat * (TAU / 48.0)).sin());
    [a.sin() * r, y, -a.cos() * r]
}

/// Six formations don't divide the 4096-beat wrap. Keep their order and
/// the progress of an in-flight morph across that boundary.
#[derive(Default)]
pub struct BeatClock(Option<f32>);

impl BeatClock {
    pub fn step(&mut self, beat_s: f32) -> f32 {
        let beat = self.0.map_or(beat_s, |last| beat_s + 4096.0 * ((last - beat_s) / 4096.0).round());
        self.0 = Some(beat);
        beat
    }
}

/// Eight-bar camera cuts. Snap to the new rail before zoom, including
/// the first frame after a show has been off air.
#[derive(Default)]
pub struct Shots {
    rig: CamRig,
    index: Option<usize>,
}

impl Shots {
    pub fn camera(&mut self, beat: f32, dt: f32, zoom: f32, drift: f32,
        pose: impl FnOnce(usize, f32) -> (V3, V3, f32)) -> Cam {
        let index = (beat / 32.0).floor().rem_euclid(4.0) as usize % 4;
        if self.index.replace(index) != Some(index) { self.rig.snap(); }
        let sw = -(beat.rem_euclid(32.0) * TAU / 64.0).cos() * drift;
        let (pos, look, closest) = pose(index, sw);
        let (pos, look) = self.rig.step(pos, look, dt, 3.0);
        let mut eye = add(look, mul(sub(pos, look), zoom.max(closest)));
        eye[1] = eye[1].max(1.0);
        Cam { pos: eye, look, fov: 52.0 }
    }
}

/// Stay outside the ring even at minimum zoom and during a push-in.
/// Clamp *after* easing too: a chord between two safe poses can cut inside.
pub fn orbit(rig: &mut CamRig, rx: &Rx, dt: f32, want: V3, look_y: f32, zoom: f32, min_radius: f32) -> Cam {
    let look = [0.0, look_y + 2.0 * rx.tension, 0.0];
    let (pos, look) = rig.step(want, look, dt, 0.8);
    let r = len([pos[0], 0.0, pos[2]]).max(1e-3);
    let zoom = zoom.max(min_radius / r);
    Cam { pos: add(look, mul(sub(pos, look), zoom)), look, fov: 52.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formations_join_smoothly_on_every_fourth_bar_and_clock_wrap() {
        for i in 0..=4 {
            let beat = i as f32 * 16.0;
            let pose = formation(beat);
            assert_eq!(pose[i % 4], 1.0);
            assert_eq!(pose.iter().sum::<f32>(), 1.0);
            for b in [beat - 0.04, beat + 0.04, beat + 4096.0 - 0.04] {
                assert!(formation(b)[i % 4] > 0.9999);
            }
            let mid = formation(beat + 8.0);
            assert_eq!((mid[i % 4], mid[(i + 1) % 4]), (0.5, 0.5));
        }
    }

    #[test]
    fn tilted_beams_fade_at_the_closest_point_in_plan_view() {
        let mut f = Frame::default();
        f.cam.pos = [0.0, 30.0, 0.0];
        for (z, expected) in [(5.0, 0.0), (9.5, 0.5), (14.0, 1.0)] {
            beam(&mut f, [-20.0, 0.0, z], [20.0, 4.0, z], 0.1, [1.0; 3], 1.0, BeamStyle::default());
            assert_eq!(f.beams.last().unwrap().colour[3], expected);
        }
    }

    #[test]
    fn stage_shows_keep_their_counts_and_clear_the_eye_at_closest_zoom() {
        let pal = Pal(vec![[1.0; 3]; 8]);
        let mut f = Frame::default();
        let mut rx = Rx::default();
        rx.bass_fast = 1.0;
        rx.bass_slow = 1.0;
        rx.kick = 1.0;
        rx.spec = [1.0; 32];
        for (name, beams, glows) in [
            ("pillars", 225, 0), ("chladni", 0, 0), ("eclipse", 96, 3),
            ("radar", 72, 0), ("tesseract", 64, 0), ("prism", 96, 0),
        ] {
            let mut show = super::super::show::by_name(name).unwrap();
            let meshes = show.build();
            let knobs: Vec<_> = show.params().iter().map(|p| match p.id.as_str() {
                "zoom" => p.min,
                "formbars" => p.default,
                _ => p.max,
            }).collect();
            show.set_params(&knobs);
            show.cut_in();
            for i in 0..256 {
                f.begin();
                rx.cam_beat = 32.0 + i as f32 * 0.5;
                rx.beat_s = rx.cam_beat;
                rx.clk = rx.cam_beat;
                rx.tension = if i % 32 < 16 { 1.0 } else { 0.0 };
                rx.impact = 1.0 - rx.tension;
                rx.kick_onset = i % 4 == 0;
                show.frame(&rx, &pal, 0.1, &mut f);
                let [x, y, z] = f.cam.pos;
                assert!(x.is_finite() && y > 0.0 && z.is_finite(), "{name}");
                assert_eq!((f.beams.len(), f.glows.len()), (beams, glows), "{name}");
                assert!(f.draws.iter().all(|d| d.mesh < meshes.len()));
                if name == "chladni" {
                    assert!(x.hypot(z) > 22.0 * 2.0_f32.sqrt() + 5.5);
                }
                for b in &f.beams {
                    for p in [b.start, b.end] {
                        assert!((p[0] - x).hypot(p[2] - z) >= 5.49, "{name}");
                        if name == "tesseract" {
                            assert!(p[1] > 0.0);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn reflection_reuses_a_prefix_and_batches_reset() {
        let mut f = Frame::default();
        for _ in 0..MAX_BEAMS {
            f.beam([0.0; 3], [0.0, 1.0, 0.0], 0.1, [1.0; 3], 1.0, BeamStyle::default());
        }
        f.glow([0.0; 3], 1.0, [1.0; 3]);
        f.mirror_floor(0.0, 140.0, 0.3);
        for _ in 1..MAX_GLOWS {
            f.glow([0.0; 3], 2.0, [1.0; 3]);
        }
        let m = f.floor.unwrap();
        assert_eq!((m.beams, m.glows), (4096, 1));
        assert_eq!((f.beams.len(), f.glows.len(), f.draws.len()), (4096, 8192, 0));
        assert_eq!(std::mem::size_of::<Beam>(), 64);
        assert_eq!(std::mem::size_of::<Glow>(), 32);
        f.begin();
        assert!(f.beams.is_empty() && f.glows.is_empty() && f.floor.is_none());
    }

    #[test]
    fn closest_zoom_keeps_both_cameras_clear_on_cut_in_and_in_motion() {
        let mut rx = Rx::default();
        rx.tension = 1.0;
        rx.impact = 1.0;
        let pal = Pal(vec![[1.0; 3]; 8]);
        let mut f = Frame::default();
        for (name, minimum) in [("spectrum", 47.5), ("basscore", 24.0)] {
            let mut show = super::super::show::by_name(name).unwrap();
            let knobs: Vec<_> = show.params().iter().map(|p| match p.id.as_str() {
                "zoom" => p.min,
                "size" | "formation" => p.max,
                _ => p.default,
            }).collect();
            show.set_params(&knobs);
            show.cut_in();
            for i in 0..256 {
                f.begin();
                rx.cam_beat = 32.0 + i as f32 * 0.5;
                rx.beat_s = rx.cam_beat;
                show.frame(&rx, &pal, 0.1, &mut f);
                let [x, y, z] = f.cam.pos;
                assert!(y > f.cam.look[1] && x.hypot(z) >= minimum - 1e-4);
                if i == 0 {
                    assert!(x > 0.8 * minimum, "first pose should already be on the arc");
                }
                for d in f.draws.iter().filter(|d| d.p[0] == 0.0) {
                    assert!(d.xf.t[2] - z >= 5.99);
                }
            }
        }
    }
}
