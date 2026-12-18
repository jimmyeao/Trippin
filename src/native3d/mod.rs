//! Native 3D shows: kit-style shows rendered by Trippin's own wgpu
//! renderer instead of the Unity engine. A spike; see
//! docs/design/native-3d-spike.md.

pub mod mesh;
pub mod neon_hall;
pub mod pass;
pub mod rx;
pub mod show;

pub use pass::{Native, header_native};
pub use show::{Pal, params_of};
