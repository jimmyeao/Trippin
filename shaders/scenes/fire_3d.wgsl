// @native fire
// @title Fire 3D
// @bloom 0.6
// @heavy
// Eight flame cannons fire in sequence above a wet stage, shedding embers and smoke.
// Drawn by Trippin's own 3D renderer (src/native3d/fire.rs, shaders/native3d/fire.wgsl)
// into the scene target before the scene pass. This file only names it:
// fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
