// @native spectrum
// @title Spectrum 3D
// @bloom 0.6
// Three counter-rotating rings of light bars wrap the live spectrum, with the sound rippling outwards over a wet floor.
// Drawn by Trippin's own 3D renderer (src/native3d/spectrum.rs, shaders/native3d/stage.wgsl)
// into the scene target before the scene pass. This file only names it:
// fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
