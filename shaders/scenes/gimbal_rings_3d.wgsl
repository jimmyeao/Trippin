// @native gimbal_rings
// @title Gimbal Rings 3D
// @bloom 0.6
// Gimbal rings, native: four nested chrome rings turning like a gyroscope over a black mirror floor, a neon strip inside each drawing round with its band and a wave of light running through them on every beat.
// Drawn by Trippin's own 3D renderer (src/native3d/gimbal_rings.rs, shaders/native3d/lit.wgsl)
// into the scene target before the scene pass; a port of the Unity show unity_gimbal_rings.
// This file only names it: fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
