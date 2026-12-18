// @native neon_wall
// @title Neon Wall 3D
// @bloom 0.6
// Neon wall, native: a neon sign spelling the track's artist and title in bent glass tube among hanging cables, each line underlined by a tube that meters its band, a wave of light sweeping across the letters on every beat.
// Drawn by Trippin's own 3D renderer (src/native3d/neon_wall.rs, shaders/native3d/lit.wgsl)
// into the scene target before the scene pass; a port of the Unity show unity_neon_wall.
// This file only names it: fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
