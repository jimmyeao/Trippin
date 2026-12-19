//! Native 3D shows: kit-style shows rendered by Trippin's own wgpu
//! renderer instead of the Unity engine. A spike; see
//! docs/design/native-3d-spike.md.

pub mod bulb_grid;
pub mod chains;
pub mod chrome_helix;
pub mod gallery_cube;
pub mod gimbal_rings;
pub mod glass_orb;
pub mod gobo;
pub mod light_forest;
pub mod lit;
pub mod mirror_cubes;
pub mod moving_heads;
pub mod mesh;
pub mod neon_font;
pub mod neon_hall;
pub mod neon_shapes;
pub mod neon_wall;
pub mod pass;
pub mod rx;
pub mod show;
pub mod xf;

pub use pass::{Native, header_native};
pub use show::{Pal, params_of};
