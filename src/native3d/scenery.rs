//! Shared frame data for the full-screen and ribbon shows.
use super::mesh::{V3, add, mul, sub};
use super::rx::Rx;
use super::show::{Cam, Frame, Pal};

pub fn globals(rx: &Rx, pal: &Pal, out: &mut Frame) {
    super::stage::haze(out, rx, pal, 0, []);
    out.g[2] = [rx.bass_fast, rx.mid_fast, rx.high_fast, rx.lum];
    for (dst, src) in out.g[12..20].iter_mut().zip(rx.spec.chunks_exact(4)) {
        dst.copy_from_slice(src);
    }
}

pub fn camera(eye: V3, look: V3, zoom: f32, fov: f32) -> Cam {
    Cam { pos: add(look, mul(sub(eye, look), zoom)), look, fov }
}

pub fn vivid(c: V3, min_sat: f32) -> V3 {
    let min = c[0].min(c[1]).min(c[2]);
    if min >= 0.999 {
        return c;
    }
    c.map(|v| 1.0 - (1.0 - v) * (min_sat / (1.0 - min)).max(1.0))
}

/// First frame and seeks carry no travel. The 4096 wrap does.
pub fn clock_delta(prev: &mut Option<f32>, clk: f32) -> f32 {
    let d = prev.replace(clk).map_or(0., |x| (clk - x).rem_euclid(4096.));
    if d < 4. { d } else { 0. }
}

/// Advance by clock deltas so changing a knob doesn't move the road
/// under the camera. Cap even at 4x Speed on an energetic passage.
#[derive(Default)]
pub struct Flight {
    last: Option<f32>,
    distance: f32,
}
impl Flight {
    pub fn step(&mut self, rx: &Rx, dt: f32, rate: f32, repeat: f32) -> f32 {
        let delta = clock_delta(&mut self.last, rx.clk);
        let beats = dt * rx.bpm.clamp(60.0, 200.0) / 60.0;
        self.distance += (delta * rate).min(2.0 * repeat * beats);
        self.distance
    }
}
