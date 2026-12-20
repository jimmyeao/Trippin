// @native djbot
// @title DJ Bot 3D
// @bloom 0.6
// A ceramic android scratches vinyl and rides the mixer under a fan of lasers.
// Drawn by Trippin's own 3D renderer (src/native3d/djbot.rs, shaders/native3d/robot.wgsl)
// into the scene target before the scene pass. This file only names it:
// fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
