// @native jellyfish
// @title Jellyfish 3D
// @bloom 0.6
// Glowing jellyfish pulse and trail fine tentacles under shafts of blue light.
// Drawn by Trippin's own 3D renderer (src/native3d/jellyfish.rs, shaders/native3d/jellyfish.wgsl)
// into the scene target before the scene pass. This file only names it:
// fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
