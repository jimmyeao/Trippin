// @native crystals
// @title Crystals 3D
// @bloom 0.6
// A flight through a spiralling tunnel of chrome crystals, with each kick travelling ahead towards a distant sun.
// Drawn by Trippin's own 3D renderer (src/native3d/crystals.rs, shaders/native3d/crystals.wgsl)
// into the scene target before the scene pass. This file only names it:
// fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
