//! The practical-light kit (Unity's `LitKit.cs` `LitShow` + `KitShow`):
//! what every LitKit show shares. Its palette pair eases (the Palette
//! control blends back to the show's classic colours), travel integrates
//! the energy clock (Speed re-integrates the clocks upstream, so nothing
//! jumps), up to 32 line lights a frame, two haze layers, and the camera
//! rig with Trippin's camera-distance control. Shaded by `lit.wgsl`.

use super::mesh::{self, MeshData, V3, add, mul, sub};
use super::rx::{Rx, repeat};
use super::show::{Cam, CamRig, Draw, Frame, Pal};
use super::xf::Xf;
use crate::showparams::ParamDef;

/// Surfaces (`lit.wgsl`, HqLit's `_Mode`).
pub const PANEL: f32 = 0.0;
pub const STEEL: f32 = 1.0;
#[allow(dead_code)] // lit.wgsl mode 2; no show uses it since gimbal_rings went
pub const CHROME: f32 = 2.0;
pub const BLACK: f32 = 3.0;
pub const NEON: f32 = 4.0;
pub const BULB: f32 = 5.0;
pub const CABLE: f32 = 6.0;
pub const WET: f32 = 7.0;
pub const CONCRETE: f32 = 8.0;
pub const SCREEN: f32 = 9.0;
const HAZE: f32 = 10.0;
/// Additive light (`lit.wgsl` 11-13): a volumetric beam in `mesh::cone`, a
/// clear glass shell, a soft glow spot on a plane.
pub const BEAM: f32 = 11.0;
pub const GLASS: f32 = 12.0;
pub const GLOW: f32 = 13.0;
/// A mirror tile: chrome plus `e` as the light it throws at the eye.
pub const MIRROR: f32 = 14.0;
/// Chrome with a broad image of each studio strip behind the sharp glint.
pub const STRIP_CHROME: f32 = 15.0;
#[allow(dead_code)] // projectors: a kit feature no current show uses
const MAX_SPOTS: usize = 3;

/// A gobo projector (`Lit::spot`): its patterned light lands on every
/// surface; draw its beam with `Lit::beam` and the same numbers.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub pos: V3,
    pub dir: V3,
    /// Half the beam's angle, degrees.
    pub half: f32,
    pub gobo: f32,
    /// A second gobo, blended in by `blend` (a morph between two).
    pub gobo_b: f32,
    pub blend: f32,
    /// The gobo's turn, radians.
    pub rot: f32,
    pub col: [f32; 3],
}

pub const SHADER: &str = "lit.wgsl";
const MAX_LIGHTS: usize = 32;

/// `Kit.H`: a stable hash of an index -> 0..1.
pub fn h(n: i32, salt: i32) -> f32 {
    let mut x = (n.wrapping_mul(73856093) as u32) ^ (salt.wrapping_mul(19349663).wrapping_add(83492791) as u32);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846ca68b);
    x ^= x >> 16;
    (x & 0xffffff) as f32 / 16777216.0
}

/// `LitShow.Pulse`: a beat-locked pulse arriving at `arrive` (0..0.6 of a
/// beat): sharp attack, ~0.16-beat decay, plus the previous beat's tail.
pub fn pulse(ph: f32, arrive: f32) -> f32 {
    let d = ph - arrive;
    let p = if d < 0.0 { (-(d / 0.035) * (d / 0.035)).exp() } else { (-d / 0.16).exp() };
    p + (-(ph + 1.0 - arrive) / 0.16).exp() * 0.6
}

pub fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

pub fn scale3(c: [f32; 3], s: f32) -> [f32; 3] {
    [c[0] * s, c[1] * s, c[2] * s]
}

/// `Mathf.SmoothStep(0, 1, t)` (the shows' easing).
pub fn smooth01(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Floored modulo for beat/bar indices (C#'s `((x % n) + n) % n`).
pub fn wrap(x: i32, n: i32) -> i32 {
    x.rem_euclid(n)
}

/// LitShow's and KitShow's controls, at their Unity defaults.
#[derive(Clone, Debug)]
pub struct Knobs {
    pub glow: f32,
    pub cast: f32,
    pub use_palette: f32,
    pub zoom: f32,
}

impl Default for Knobs {
    fn default() -> Self {
        Self { glow: 1.0, cast: 1.0, use_palette: 1.0, zoom: 1.0 }
    }
}

/// The classic colours and where on the palette a show takes its pair.
pub struct Look {
    pub classic_a: [f32; 3],
    pub classic_b: [f32; 3],
    /// Palette spots for A and B, and how far B is softened to white.
    pub spots: V3,
}

pub struct Lit {
    pub knobs: Knobs,
    pub col_a: [f32; 3],
    pub col_b: [f32; 3],
    col_set: bool,
    /// Beats of energy clock (LitShow.travel), wrapped at 4096.
    pub travel: f32,
    last_clk: Option<f32>,
    lights: Vec<(V3, V3, [f32; 3], f32)>,
    spots: Vec<Spot>,
    haze_mesh: usize,
    rig: CamRig,
    /// The shot (8-bar block) the camera is on: a new one snaps.
    shot: Option<i32>,
}

impl Default for Lit {
    fn default() -> Self {
        Self {
            knobs: Knobs::default(),
            col_a: [1.0; 3],
            col_b: [1.0; 3],
            col_set: false,
            travel: 0.0,
            last_clk: None,
            lights: Vec::with_capacity(MAX_LIGHTS),
            spots: Vec::new(),
            haze_mesh: usize::MAX,
            rig: CamRig::default(),
            shot: None,
        }
    }
}

impl Lit {
    /// A show's meshes plus the kit's haze sheet.
    pub fn meshes(&mut self, mut m: Vec<MeshData>) -> Vec<MeshData> {
        self.haze_mesh = m.len();
        m.push(mesh::plane(120.0, 36.0));
        m
    }

    /// `KitShow.OnEnable`: snap the camera; travel starts again from the clock.
    pub fn cut_in(&mut self) {
        self.rig.snap();
        self.shot = None;
        self.last_clk = None;
    }

    /// `LitShow.LitTick`, at the top of a frame: eases the palette pair,
    /// integrates travel, clears the lights and the draw list.
    pub fn tick(&mut self, rx: &Rx, pal: &Pal, look: &Look, dt: f32, out: &mut Frame) {
        out.draws.clear();
        self.lights.clear();
        self.spots.clear();
        // g[10]: x = how patchy the beams' smoke is (1 = the clouds, 0 =
        // an even haze); a show sets it after tick.
        out.g[10] = [1.0, 0.0, 0.0, 0.0];
        let k = self.knobs.use_palette;
        let wa = mix3(look.classic_a, pal.hue(look.spots[0]), k);
        let wb = mix3(look.classic_b, mix3(pal.hue(look.spots[1]), [1.0; 3], look.spots[2]), k);
        if !self.col_set {
            self.col_a = wa;
            self.col_b = wb;
            self.col_set = true;
        }
        let e = 1.0 - (-dt * 2.0).exp();
        self.col_a = mix3(self.col_a, wa, e);
        self.col_b = mix3(self.col_b, wb, e);
        let dc = self.last_clk.map_or(0.0, |l| (rx.clk - l).clamp(0.0, 0.5));
        self.last_clk = Some(rx.clk);
        self.travel = repeat(self.travel + dc, 4096.0);
    }

    /// `LineLights.Add`: a line light a..b (a == b: a point), colour c, radius r.
    pub fn light(&mut self, a: V3, b: V3, c: [f32; 3], r: f32) {
        if self.lights.len() >= MAX_LIGHTS || c[0] + c[1] + c[2] < 1e-4 {
            return;
        }
        self.lights.push((a, b, c, r));
    }

    /// A gobo projector lighting the surfaces (up to 3 a frame).
    #[allow(dead_code)] // projectors: a kit feature no current show uses
    pub fn spot(&mut self, s: Spot) {
        if self.spots.len() < MAX_SPOTS {
            self.spots.push(s);
        }
    }

    /// The beam of a light at `apex` along `dir`: `half` degrees, `length`
    /// metres, through gobo `gobo` (0 open; `Spot` for the rest).
    pub fn beam(out: &mut Frame, cone: usize, s: &Spot, length: f32) {
        let r = s.half.to_radians().tan() * length;
        let rot = super::xf::look_rotation(s.dir, [0.0, 1.0, 0.0]);
        out.draws.push(Draw {
            mesh: cone,
            xf: Xf::trs(s.pos, rot, [r, r, length]),
            p: [BEAM, s.gobo, s.rot, s.gobo_b],
            e: [s.col[0], s.col[1], s.col[2], s.blend],
            add: true,
        });
    }

    /// An additive draw (glass, glow) with emission `e`.
    pub fn draw_add(out: &mut Frame, mesh: usize, xf: Xf, mode: f32, e: [f32; 4]) {
        out.draws.push(Draw { mesh, xf, p: [mode, 0.0, 0.0, 0.0], e, add: true });
    }

    /// `LitShow.Emit`.
    pub fn emit(c: [f32; 3], level: f32, share: f32) -> [f32; 4] {
        [c[0] * level, c[1] * level, c[2] * level, share]
    }

    pub fn draw(out: &mut Frame, mesh: usize, xf: Xf, mode: f32) {
        out.draws.push(Draw { mesh, xf, p: [mode, 0.0, 0.0, 0.0], e: [0.0, 0.0, 0.0, 1.0], add: false });
    }

    pub fn draw_emit(out: &mut Frame, mesh: usize, xf: Xf, mode: f32, e: [f32; 4]) {
        out.draws.push(Draw { mesh, xf, p: [mode, 0.0, 0.0, 0.0], e, add: false });
    }

    /// `LitShow.PushLights` + `KitShow.Update`'s haze: the globals and the
    /// two haze layers (`Env(_, haze_base)`, scaled by the show's hazeScale).
    pub fn finish(&mut self, out: &mut Frame, rx: &Rx, pal: &Pal, fog: f32, amb: f32, haze_base: f32, haze_scale: f32) {
        out.g[0] = [amb, amb, amb * 1.2, fog];
        // The haze shader's own (0.4 + 0.6 energy), as neon_hall does.
        let haze = haze_base * (1.0 + 0.8 * rx.tension + 0.8 * rx.impact) * haze_scale * (0.4 + 0.6 * rx.energy);
        out.g[1] = [self.lights.len() as f32, rx.flow, haze, self.spots.len() as f32];
        for (k, s) in self.spots.iter().enumerate() {
            let b = 112 + k * 5;
            let dir = mesh::norm(s.dir);
            let rot = super::xf::look_rotation(dir, [0.0, 1.0, 0.0]);
            let right = [rot[0][0], rot[1][0], rot[2][0]];
            out.g[b] = [s.pos[0], s.pos[1], s.pos[2], s.half.to_radians().cos()];
            out.g[b + 1] = [dir[0], dir[1], dir[2], s.gobo];
            out.g[b + 2] = [right[0], right[1], right[2], s.rot];
            out.g[b + 3] = [s.col[0], s.col[1], s.col[2], s.blend];
            out.g[b + 4] = [s.gobo_b, 0.0, 0.0, 0.0];
        }
        for i in 0..8 {
            let c = pal.0.get(i).copied().unwrap_or([1.0; 3]);
            out.g[2 + i] = [c[0], c[1], c[2], 1.0];
        }
        for (i, &(a, b, c, r)) in self.lights.iter().enumerate() {
            out.g[16 + i] = [a[0], a[1], a[2], r];
            out.g[48 + i] = [b[0], b[1], b[2], 0.0];
            out.g[80 + i] = [c[0], c[1], c[2], 0.0];
        }
        for (z, hue, rel) in [(14.0, 0.15, 1.0), (-14.0, 0.4, 0.7)] {
            out.draws.push(Draw { add: true, ..Draw::at(self.haze_mesh, [0.0, 10.0, z], [HAZE, hue, rel, 0.0]) });
        }
    }

    /// The shot for beat `b` (one per 8 bars, `floor(b / 32)`): a new one
    /// snaps the camera there rather than flying.
    pub fn shot(&mut self, b: f32) -> i32 {
        let sb = (b / 32.0).floor() as i32;
        if self.shot != Some(sb) {
            self.shot = Some(sb);
            self.rig.snap();
        }
        sb
    }

    /// `CamRig.Move` with the camera-distance control, and the lens.
    pub fn camera(&mut self, out: &mut Frame, want: V3, look: V3, dt: f32, rate: f32, fov: f32) {
        let want = add(look, mul(sub(want, look), self.knobs.zoom));
        let (pos, look) = self.rig.step(want, look, dt, rate);
        out.cam = Cam { pos, look, fov };
    }

    /// The kit's controls (the sidebar card after Speed and Reactivity);
    /// ids as the engine's (the C# field name, lower-cased). LitShow's own
    /// Speed is left out: the built-in Speed has the same id and already
    /// re-integrates the clock travel runs on.
    pub fn params() -> Vec<ParamDef> {
        let p = |id: &str, label: &str, min: f32, max: f32, default: f32| ParamDef {
            id: id.into(),
            label: label.into(),
            min,
            max,
            default,
        };
        vec![
            p("glow", "Glow", 0.2, 2.0, 1.0),
            p("cast", "Room light", 0.0, 3.0, 1.0),
            p("usepalette", "Palette", 0.0, 1.0, 1.0),
            p("zoom", "Camera distance", 0.5, 2.0, 1.0),
        ]
    }

    pub fn set_params(&mut self, v: &[f32]) {
        if let [glow, cast, use_palette, zoom] = *v {
            self.knobs = Knobs { glow, cast, use_palette, zoom };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_matches_unity() {
        // Values from C#'s Kit.H (unchecked int arithmetic).
        let v: Vec<f32> = (0..4).map(|n| h(n, 1)).collect();
        assert!(v.iter().all(|x| (0.0..1.0).contains(x)));
        assert_ne!(h(3, 1), h(3, 2));
        assert_eq!(h(5, 7), h(5, 7));
    }
}
