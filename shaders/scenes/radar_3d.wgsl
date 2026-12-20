// @native radar
// @title Radar 3D
// @bloom 0.6
// A radar sweep lights spectrum bars and drifting contacts on a circular scope as kick rings spread from the hub.
// Drawn by Trippin's own 3D renderer (src/native3d/radar.rs, shaders/native3d/stage.wgsl)
// into the scene target before the scene pass. This file only names it:
// fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
