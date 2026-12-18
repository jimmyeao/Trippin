//! What a native show is: geometry built once, then per frame a camera, a
//! draw list and its shader's globals, from the eased music (`Rx`).

use super::mesh::{MeshData, V3};
use super::rx::Rx;

/// Up to this many vec4 globals per show (its shader's `f.g`).
pub const GLOBALS: usize = 64;
/// Draws per frame (each gets a slot in the per-draw uniform buffer).
pub const MAX_DRAWS: usize = 256;

/// Trippin's palette as the 8 colours the engine gets (`link::palette_colours`).
#[derive(Clone, Debug)]
pub struct Pal(pub Vec<[f32; 3]>);

impl Pal {
    /// `TrippinLink.Palette`: t wraps, linear between the 8 stops.
    pub fn at(&self, t: f32) -> [f32; 3] {
        if self.0.len() < 8 {
            return [1.0; 3];
        }
        let t = super::rx::repeat(t, 1.0) * 7.0;
        let i = (t as usize).min(6);
        let f = t - i as f32;
        let (a, b) = (self.0[i], self.0[i + 1]);
        [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f, a[2] + (b[2] - a[2]) * f]
    }

    /// `Kit.Hue`: the palette colour normalised to full brightness.
    pub fn hue(&self, t: f32) -> [f32; 3] {
        let c = self.at(t);
        let mx = c[0].max(c[1]).max(c[2]).max(1e-3);
        [c[0] / mx, c[1] / mx, c[2] / mx]
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Cam {
    pub pos: V3,
    pub look: V3,
    /// Vertical field of view, degrees (Unity's `fieldOfView`).
    pub fov: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Draw {
    /// Index into the meshes `build` returned.
    pub mesh: usize,
    /// Where the mesh sits (the shows only translate their parts).
    pub at: V3,
    /// Per-draw parameters for the shader (neon hall: mode, portal index).
    pub p: [f32; 4],
    /// Added onto what's drawn (haze, glows): after the opaque draws, no
    /// depth write, both faces, kept out of the depth pre-pass.
    pub add: bool,
}

pub struct Frame {
    pub cam: Cam,
    pub g: [[f32; 4]; GLOBALS],
    pub draws: Vec<Draw>,
}

impl Default for Frame {
    fn default() -> Self {
        Self {
            cam: Cam { pos: [0.0, 1.0, -5.0], look: [0.0; 3], fov: 60.0 },
            g: [[0.0; 4]; GLOBALS],
            draws: Vec::new(),
        }
    }
}

pub trait Show: Send {
    /// The WGSL file in `shaders/native3d/` that draws it.
    fn shader(&self) -> &'static str;
    /// Its meshes, made once; `Draw::mesh` indexes this list.
    fn build(&mut self) -> Vec<MeshData>;
    /// The show comes on air (`KitShow.OnEnable`): snap the camera.
    fn cut_in(&mut self) {}
    fn frame(&mut self, rx: &Rx, pal: &Pal, dt: f32, out: &mut Frame);
    /// Its own controls (the sidebar's show controls, after Speed and
    /// Reactivity), and their values in that order before each frame.
    fn params(&self) -> Vec<crate::showparams::ParamDef> {
        Vec::new()
    }
    fn set_params(&mut self, _v: &[f32]) {}
}

/// A show's own controls, by its `// @native` id (none for an unknown one).
pub fn params_of(name: &str) -> Vec<crate::showparams::ParamDef> {
    by_name(name).map(|s| s.params()).unwrap_or_default()
}

/// A show by its `// @native <name>` id.
pub fn by_name(name: &str) -> Option<Box<dyn Show>> {
    match name {
        "neon_hall" => Some(Box::new(super::neon_hall::NeonHall::default())),
        _ => None,
    }
}

/// Eases the camera towards a pose; snaps on cut-in (`CamRig.Move`).
#[derive(Clone, Debug, Default)]
pub struct CamRig {
    pos: V3,
    look: V3,
    set: bool,
}

impl CamRig {
    pub fn snap(&mut self) {
        self.set = false;
    }

    pub fn step(&mut self, want: V3, look: V3, dt: f32, rate: f32) -> (V3, V3) {
        use super::mesh::lerp3;
        if !self.set {
            self.pos = want;
            self.look = look;
            self.set = true;
        }
        let k = 1.0 - (-dt * rate).exp();
        self.pos = lerp3(self.pos, want, k);
        self.look = lerp3(self.look, look, k);
        (self.pos, self.look)
    }
}
