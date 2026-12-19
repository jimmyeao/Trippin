// @native synthwave
// @title Synthwave 3D
// @bloom 0.6
// A banking flight down a neon road through gridded hills towards a striped sunset.
// Drawn by Trippin's own 3D renderer (src/native3d/synthwave.rs, shaders/native3d/synthwave.wgsl)
// into the scene target before the scene pass. This file only names it:
// fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
