// @native kinetic
// @title Kinetic 3D
// @bloom 0.6
// A suspended grid of luminous balls moves as a single surface, tracing spectrum history and kick ripples.
// Drawn by Trippin's own 3D renderer (src/native3d/kinetic.rs, shaders/native3d/gear.wgsl)
// into the scene target before the scene pass. This file only names it:
// fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
