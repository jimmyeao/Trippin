// @native robot_band
// @title Robot Band 3D
// @bloom 0.6
// Four androids play drums, bass, keys and vocals on a mirrored stage.
// Drawn by Trippin's own 3D renderer (src/native3d/robot_band.rs, shaders/native3d/robot.wgsl)
// into the scene target before the scene pass. This file only names it:
// fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
