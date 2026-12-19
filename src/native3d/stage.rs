//! Kit's light bars, glow sprites and wet stage. A beam here is a
//! billboard, cheap enough for a whole display. Lit::beam still draws
//! the volume inside a gobo projector's cone.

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
    pub draws: usize,
    pub beams: usize,
    pub glows: usize,
}

pub fn param(id: &str, label: &str, min: f32, max: f32, default: f32) -> ParamDef {
    ParamDef { id: id.into(), label: label.into(), min, max, default }
}

/// stage.wgsl shares the kit's haze between the bar and membrane shows.
/// g[0..3] are the plate's, g[3] the air and g[4..12] the palette.
pub fn haze(out: &mut Frame, rx: &Rx, pal: &Pal, mesh: usize, layers: [(V3, f32, f32); 2]) {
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
                "size" => p.max,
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
