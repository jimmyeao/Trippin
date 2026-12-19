//! Native 3D shows: kit-style shows rendered by Trippin's own wgpu
//! renderer instead of the Unity engine. A spike; see
//! docs/design/native-3d-spike.md.

pub mod basscore;
#[cfg(test)]
mod batch_tests;
mod booth;
pub mod bubbles;
pub mod bulb_grid;
pub mod cdj;
pub mod chains;
pub mod chladni;
pub mod chrome;
pub mod chrome_helix;
pub mod crystals;
pub mod decks;
pub mod eclipse;
pub mod fibres;
pub mod fire;
pub mod fireflies;
pub mod gallery_cube;
pub mod gear;
mod gear_mesh;
pub mod gimbal_rings;
pub mod glass_orb;
pub mod groovebox;
pub mod ink;
pub mod jellyfish;
pub mod kinetic;
pub mod lava;
pub mod light_forest;
pub mod lightstorm;
pub mod lit;
pub mod maps;
pub mod mesh;
pub mod meteors;
pub mod mirror_cubes;
pub mod mirrors;
pub mod moving_heads;
pub mod murmuration;
pub mod neon_font;
pub mod neon_hall;
pub mod neon_shapes;
pub mod neon_wall;
pub mod ocean;
pub mod pass;
mod particles;
pub mod pendulum;
pub mod pillars;
pub mod pixelbars;
pub mod prism;
pub mod radar;
pub mod ribbon;
pub mod rx;
pub mod scenery;
pub mod show;
pub mod spectrum;
pub mod stage;
pub mod synthwave;
pub mod tesseract;
pub mod tidal_cathedral;
pub mod tunnel;
pub mod winter;
pub mod xf;

pub use pass::{Native, header_native};
pub use show::{Pal, params_of};
