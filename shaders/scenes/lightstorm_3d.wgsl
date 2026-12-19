// @native lightstorm
// @title Lightstorm 3D
// @bloom 0.6
// A rig of 48 heads sweeps thin laser cores and broad cones through six formations over a wet stage.
// Drawn by Trippin's own 3D renderer (src/native3d/lightstorm.rs, shaders/native3d/stage.wgsl)
// into the scene target before the scene pass. This file only names it:
// fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
