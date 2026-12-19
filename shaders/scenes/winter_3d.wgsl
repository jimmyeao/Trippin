// @native winter
// @title Winter 3D
// @bloom 0.6
// Snow swirls over an alpine village under three strings of chasing lights.
// Drawn by Trippin's own 3D renderer (src/native3d/winter.rs, shaders/native3d/clearing.wgsl)
// into the scene target before the scene pass. This file only names it:
// fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
