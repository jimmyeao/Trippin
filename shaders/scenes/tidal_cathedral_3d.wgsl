// @native tidal_cathedral
// @title Tidal Cathedral 3D
// @bloom 0.6
// Pairs of glass sails billow under pointed arches above a dark sea and a stained-glass rose.
// Drawn by Trippin's own 3D renderer (src/native3d/tidal_cathedral.rs, shaders/native3d/tidal_cathedral.wgsl)
// into the scene target before the scene pass. This file only names it:
// fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
