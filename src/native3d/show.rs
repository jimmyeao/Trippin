//! What a native show is: geometry built once, then per frame a camera, a
//! draw list and its shader's globals, from the eased music (`Rx`).

use super::mesh::{MeshData, V3};
use super::rx::Rx;
use super::stage::{Beam, BeamStyle, Floor, Glow, MAX_BEAMS, MAX_GLOWS};
use super::xf::Xf;

/// Up to this many vec4 globals per show (its shader's `f.g`).
pub const GLOBALS: usize = 128;
/// Draws per frame (each gets a slot in the per-draw uniform buffer).
pub const MAX_DRAWS: usize = 1024;
pub const MAX_INSTANCES: usize = 8192;

/// Vertex inputs for the show's vs_main. All use the same Frame
/// and replay exactly the same geometry for depth, colour and reflections.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Geometry {
    Mesh,
    /// The eight vec4 rows of DrawU follow the mesh at locations 3..10.
    Instanced,
    /// No vertex buffers. Each draw names a strip size and instance count.
    Strips,
    /// Full-screen triangles and procedural sprites without mesh uploads.
    Screen,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Sky,
    /// Procedural quads. Only surviving cutout fragments write depth.
    Cutout,
    Sprites,
    Add,
    /// Alpha-blended pass (`fs_alpha`); no show uses it since ink went.
    #[allow(dead_code)]
    Alpha,
}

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
    /// Where the mesh sits, turned and scaled (`Matrix4x4.TRS`).
    pub xf: Xf,
    /// Per-draw parameters for the shader (neon hall: mode, portal index).
    pub p: [f32; 4],
    /// The kit shader's `_Emit`: rgb x level, w the lit share.
    pub e: [f32; 4],
    /// Added onto what's drawn (haze, glows): after the opaque draws, no
    /// depth write, both faces, kept out of the depth pre-pass.
    pub add: bool,
}

impl Draw {
    /// An opaque draw translated to `at`.
    pub fn at(mesh: usize, at: V3, p: [f32; 4]) -> Self {
        Self { mesh, xf: Xf::t(at), p, e: [0.0; 4], add: false }
    }
}

pub struct Frame {
    /// Width over height of the target (set before `Show::frame`).
    pub aspect: f32,
    pub cam: Cam,
    pub up: V3,
    /// Optional beam depth fade in camera space. Start/end at the
    /// centre, then start/end at the frame edge. Zero keeps the Kit fade.
    pub beam_depth: [f32; 4],
    pub(super) strips: Vec<(u32, u32)>,
    pub g: [[f32; 4]; GLOBALS],
    pub draws: Vec<Draw>,
    pub sprites: u32,
    pub(super) fields: [super::particles::Field; 2],
    pub(super) beams: Vec<Beam>,
    pub(super) glows: Vec<Glow>,
    pub(super) floor: Option<Floor>,
}

impl Default for Frame {
    fn default() -> Self {
        Self {
            aspect: 16.0 / 9.0,
            up: [0.0, 1.0, 0.0],
            beam_depth: [0.0; 4],
            strips: Vec::new(),
            cam: Cam { pos: [0.0, 1.0, -5.0], look: [0.0; 3], fov: 60.0 },
            g: [[0.0; 4]; GLOBALS],
            draws: Vec::new(),
            sprites: 0,
            fields: Default::default(),
            beams: Vec::new(),
            glows: Vec::new(),
            floor: None,
        }
    }
}

impl Frame {
    pub(super) fn begin(&mut self) {
        self.up = [0.0, 1.0, 0.0];
        self.beam_depth = [0.0; 4];
        self.strips.clear();
        self.draws.clear();
        self.sprites = 0;
        for field in &mut self.fields { field.clear(); }
        self.beams.clear();
        self.glows.clear();
        self.floor = None;
    }

    /// Geometry::Strips uses the mesh slot to index a generated draw.
    pub fn strips(&mut self, vertices: u32, instances: u32, p: [f32; 4], add: bool) {
        let id = self.strips.len();
        self.strips.push((vertices, instances));
        self.draws.push(Draw { add, ..Draw::at(id, [0.0; 3], p) });
    }

    /// BeamPool segment. Width in metres at a, colour at unit intensity.
    pub fn beam(&mut self, a: V3, b: V3, width: f32, colour: V3, intensity: f32, style: BeamStyle) {
        if self.beams.len() >= MAX_BEAMS {
            static WARN: std::sync::Once = std::sync::Once::new();
            WARN.call_once(|| eprintln!("native3d: more than {MAX_BEAMS} beams, dropping excess"));
            return;
        }
        self.beams.push(Beam {
            start: [a[0], a[1], a[2], width],
            end: [b[0], b[1], b[2], style.spread],
            colour: [colour[0], colour[1], colour[2], intensity],
            shape: [style.core, style.smoke, style.fade, style.hot],
        });
    }

    /// GlowPool sprite. Size is the full diameter, colour linear HDR.
    pub fn glow(&mut self, pos: V3, size: f32, colour: V3) {
        if self.glows.len() >= MAX_GLOWS {
            static WARN: std::sync::Once = std::sync::Once::new();
            WARN.call_once(|| eprintln!("native3d: more than {MAX_GLOWS} glows, dropping excess"));
            return;
        }
        self.glows.push(Glow {
            centre: [pos[0], pos[1], pos[2], size],
            colour: [colour[0], colour[1], colour[2], 0.0],
        });
    }

    /// Reflect everything submitted so far. Add unreflected props (haze,
    /// Basscore's shafts) afterwards. The reflections cost no extra slots.
    pub fn mirror_floor(&mut self, y: f32, fog: f32, gain: f32) {
        self.floor = Some(Floor {
            y, fog, gain,
            draws: self.draws.len(),
            beams: self.beams.len(),
            glows: self.glows.len(),
        });
    }
}

pub trait Show: Send {
    /// Capacities for up to two independently integrated burst fields.
    fn particle_counts(&self) -> &'static [u32] { &[] }
    fn screens(&self) -> &'static [Screen] { &[] }
    /// sRGB maps, cached on the renderer's device.
    fn images(&self) -> &'static [super::maps::Map] { &[] }
    /// Opt mesh colour passes into group 1. A shared shader can declare
    /// more slots than a particular show needs to populate.
    fn mesh_map_slots(&self) -> usize { 0 }
    /// Blend the transparent list back to front instead of summing it.
    fn alpha(&self) -> bool { false }
    /// A fixed topology mesh whose vertices alone change each frame.
    fn dynamic_mesh(&self) -> Option<(usize, &[super::mesh::Vertex])> { None }
    fn geometry(&self) -> Geometry {
        Geometry::Mesh
    }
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
    /// The sign line Trippin sends a sign show (the Unity link's `text`).
    fn set_text(&mut self, _t: &str) {}
    /// A whole new mesh list after `frame` (the words of a sign changed).
    fn new_meshes(&mut self) -> Option<Vec<MeshData>> {
        None
    }
}

/// A show's own controls, by its `// @native` id (none for an unknown one).
pub fn params_of(name: &str) -> Vec<crate::showparams::ParamDef> {
    by_name(name).map(|s| s.params()).unwrap_or_default()
}

/// A show by its `// @native <name>` id.
pub fn by_name(name: &str) -> Option<Box<dyn Show>> {
    match name {
        "spectrum" => Some(Box::new(super::spectrum::Spectrum::default())),
        "basscore" => Some(Box::new(super::basscore::Basscore::default())),
        "pillars" => Some(Box::new(super::pillars::Pillars::default())),
        "chladni" => Some(Box::new(super::chladni::Chladni::default())),
        "eclipse" => Some(Box::new(super::eclipse::Eclipse::default())),
        "radar" => Some(Box::new(super::radar::Radar::default())),
        "tesseract" => Some(Box::new(super::tesseract::Tesseract::default())),
        "prism" => Some(Box::new(super::prism::Prism::default())),
        "murmuration" => Some(Box::new(super::murmuration::Murmuration::default())),
        "crystals" => Some(Box::new(super::crystals::Crystals::default())),
        "fibres" => Some(Box::new(super::fibres::Fibres::default())),
        "kinetic" => Some(Box::new(super::kinetic::Kinetic::default())),
        "pixelbars" => Some(Box::new(super::pixelbars::PixelBars::default())),
        "mirrors" => Some(Box::new(super::mirrors::Mirrors::default())),
        "lightstorm" => Some(Box::new(super::lightstorm::Lightstorm::default())),
        "tunnel" => Some(Box::new(super::tunnel::Tunnel::default())),
        "lava" => Some(Box::new(super::lava::Lava::default())),
        "chrome" => Some(Box::new(super::chrome::Chrome::default())),
        "ocean" => Some(Box::new(super::ocean::Ocean::default())),
        "synthwave" => Some(Box::new(super::synthwave::Synthwave::default())),
        "pendulum" => Some(Box::new(super::pendulum::Pendulum::default())),
        "jellyfish" => Some(Box::new(super::jellyfish::Jellyfish::default())),
        "tidal_cathedral" => Some(Box::new(super::tidal_cathedral::TidalCathedral::default())),
        "groovebox" => Some(Box::new(super::groovebox::Groovebox::default())),
        "decks" => Some(Box::new(super::decks::Decks::default())),
        "cdj" => Some(Box::new(super::cdj::Cdj::default())),
        "fireflies" => Some(Box::new(super::fireflies::Fireflies::default())),
        "winter" => Some(Box::new(super::winter::Winter::default())),
        "meteors" => Some(Box::new(super::meteors::Meteors::default())),
        "bubbles" => Some(Box::new(super::bubbles::Bubbles::default())),
        "fire" => Some(Box::new(super::fire::Fire::default())),
        "djbot" => Some(Box::new(super::djbot::DjBot::default())),
        "robot_rave" => Some(Box::new(super::robot_rave::Rave::default())),
        "assembly" => Some(Box::new(super::assembly::Assembly::default())),
        "robot_club" => Some(Box::new(super::djbot::DjBot::club())),
        "robot_band" => Some(Box::new(super::robot_band::Band::default())),
        "dj_battle" => Some(Box::new(super::dj_battle::Battle::default())),
        "fluid" => Some(Box::new(super::fluid::Fluid::default())),
        "marble" => Some(Box::new(super::marble::Marble::default())),
        "kaleido" => Some(Box::new(super::kaleido::Kaleido::default())),
        "lasers" => Some(Box::new(super::lasers::Lasers::default())),
        "laser_tunnel" => Some(Box::new(super::laser_tunnel::LaserTunnel::default())),
        "fold_theatre" => Some(Box::new(super::fold_theatre::FoldTheatre)),
        "pearl_diver" => Some(Box::new(super::pearl_diver::PearlDiver)),
        "reed_engine" => Some(Box::new(super::reed_engine::ReedEngine)),
        "atlas_moth" => Some(Box::new(super::atlas_moth::AtlasMoth)),
        "crown_tide" => Some(Box::new(super::crown_tide::CrownTide)),
        "hot_shop" => Some(Box::new(super::hot_shop::HotShop)),
        "escapement" => Some(Box::new(super::escapement::Escapement)),
        "lyra_cascade" => Some(Box::new(super::lyra_cascade::LyraCascade)),
        "vesper_quill" => Some(Box::new(super::vesper_quill::VesperQuill)),
        "cinder_vault" => Some(Box::new(super::cinder_vault::CinderVault)),
        "leviathan_engine" => Some(super::impact::Scene::Engine.show()),
        "liquid_god" => Some(super::impact::Scene::Face.show()),
        "reactor" => Some(super::impact::Scene::Reactor.show()),
        "shard_storm" => Some(super::impact::Scene::Shards.show()),
        "infinity_cathedral" => Some(super::impact::Scene::Cathedral.show()),
        "chrome_serpent" => Some(super::impact::Scene::Serpent.show()),
        "singularity" => Some(super::impact::Scene::Cube.show()),
        "neon_downpour" => Some(super::impact::Scene::Rain.show()),
        "solar_scarab" => Some(super::impact::Scene::Scarab.show()),
        "night_watch" => Some(super::impact::Scene::Owl.show()),
        "aeolian_harp" => Some(super::impact::Scene::Harp.show()),
        "regal_steel" => Some(super::impact::Scene::Crown.show()),
        "pearl_chamber" => Some(super::impact::Scene::Shell.show()),
        "jet_intake" => Some(super::impact::Scene::Jet.show()),
        "needle_drop" => Some(super::impact::Scene::Vinyl.show()),
        "six_stroke" => Some(super::impact::Scene::Pistons.show()),
        "arc_rails" => Some(super::impact::Scene::Rails.show()),
        "wide_open" => Some(super::impact::Scene::Iris.show()),
        "grand_fan" => Some(super::impact::Scene::Fan.show()),
        "panorama" => Some(super::impact::Scene::Panorama.show()),
        "crystal_ballroom" => Some(super::impact::Scene::Ballroom.show()),
        "scissor_lasers" => Some(super::impact::Scene::Scissor.show()),
        "summit_array" => Some(super::impact::Scene::Summit.show()),
        "endless_fold" => Some(super::impact::Scene::Fold.show()),
        "heart_of_fire" => Some(super::impact::Scene::Heart.show()),
        "trefoil_cable" => Some(super::impact::Scene::Cable.show()),
        "borrowed_time" => Some(super::impact::Scene::Time.show()),
        "spine_garden" => Some(super::impact::Scene::Spines.show()),
        "gravity_well" => Some(super::impact::Scene::Gravity.show()),
        "flux_drive" => Some(Box::new(super::flux_drive::FluxDrive)),
        "pelagic_lace" => Some(Box::new(super::pelagic_lace::PelagicLace)),
        "pin_atlas" => Some(Box::new(super::pin_atlas::PinAtlas)),
        "switchyard" => Some(Box::new(super::switchyard::Switchyard)),
        "colossus" => Some(Box::new(super::colossus::Colossus::default())),
        "leviathan" => Some(Box::new(super::leviathan::Leviathan::default())),
        "neon_hall" => Some(Box::new(super::neon_hall::NeonHall::default())),
        "bulb_grid" => Some(Box::new(super::bulb_grid::BulbGrid::default())),
        "chrome_helix" => Some(Box::new(super::chrome_helix::ChromeHelix::default())),
        "light_forest" => Some(Box::new(super::light_forest::LightForest::default())),
        "gallery_cube" => Some(Box::new(super::gallery_cube::GalleryCube::default())),
        "chains" => Some(Box::new(super::chains::Chains::default())),
        "neon_wall" => Some(Box::new(super::neon_wall::NeonWall::default())),
        "mirror_cubes" => Some(Box::new(super::mirror_cubes::MirrorCubes::default())),
        "glass_orb" => Some(Box::new(super::glass_orb::GlassOrb::default())),
        "moving_heads" => Some(Box::new(super::moving_heads::MovingHeads::default())),
        "neon_shapes" => Some(Box::new(super::neon_shapes::NeonShapes::default())),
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
