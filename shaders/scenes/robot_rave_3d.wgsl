// @native robot_rave
// @title Robot Rave 3D
// @bloom 0.6
// Seven androids trade breaking moves on a floor of LED rings and clear a circle for a solo.
// Drawn by Trippin's own 3D renderer (src/native3d/robot_rave.rs, shaders/native3d/robot.wgsl)
// into the scene target before the scene pass. This file only names it:
// fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
