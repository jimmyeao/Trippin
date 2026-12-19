// @native cdj
// @title CDJ 3D
// @bloom 0.6
// A pair of club media players scroll waveforms and trade tracks across a four-channel mixer.
// Drawn by Trippin's own 3D renderer (src/native3d/cdj.rs, shaders/native3d/booth.wgsl)
// into the scene target before the scene pass. This file only names it:
// fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
