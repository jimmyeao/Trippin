// @native fibres
// @title Fibres 3D
// @bloom 0.6
// A field of 70,400 glowing fibre tips bends in waves of wind and rings from the kick.
// Drawn by Trippin's own 3D renderer (src/native3d/fibres.rs, shaders/native3d/fibres.wgsl)
// into the scene target before the scene pass. This file only names it:
// fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
