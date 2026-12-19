// @native robot_club
// @title Robot Club 3D
// @bloom 0.36
// A crowd of robots dances in front of an android DJ under a laser fan.
// Drawn by Trippin's own 3D renderer (src/native3d/robot_club.rs, shaders/native3d/robot.wgsl)
// into the scene target before the scene pass. This file only names it:
// fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
