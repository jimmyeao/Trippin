// @native mirrors
// @title Mirrors 3D
// @bloom 0.6
// A wall of 144 pivoting mirrors throws two moving spotlights back through the haze.
// Drawn by Trippin's own 3D renderer (src/native3d/mirrors.rs, shaders/native3d/gear.wgsl)
// into the scene target before the scene pass. This file only names it:
// fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
