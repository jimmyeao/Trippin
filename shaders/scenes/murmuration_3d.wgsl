// @native murmuration
// @title Murmuration 3D
// @bloom 0.6
// A flock of 1,500 lights wheels through the dark as a fold travels through it on each kick.
// Drawn by Trippin's own 3D renderer (src/native3d/murmuration.rs, shaders/native3d/stage.wgsl)
// into the scene target before the scene pass. This file only names it:
// fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
