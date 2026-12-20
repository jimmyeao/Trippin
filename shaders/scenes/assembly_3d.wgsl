// @native assembly
// @title Assembly 3D
// @bloom 0.6
// Eight industrial robot arms tend a rippling plasma core and scatter sparks.
// Drawn by Trippin's own 3D renderer (src/native3d/assembly.rs, shaders/native3d/robot.wgsl)
// into the scene target before the scene pass. This file only names it:
// fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
