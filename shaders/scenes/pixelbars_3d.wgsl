// @native pixelbars
// @title Pixel Bars 3D
// @bloom 0.6
// A curved wall of 32 tilting LED bars runs spectrum meters, chases and waves under warm blinders.
// Drawn by Trippin's own 3D renderer (src/native3d/pixelbars.rs, shaders/native3d/gear.wgsl)
// into the scene target before the scene pass. This file only names it:
// fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
