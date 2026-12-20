// @native fireflies
// @title Fireflies 3D
// @bloom 0.6
// Fireflies gather in a moonlit forest as each kick sends a wave through the swarm.
// Drawn by Trippin's own 3D renderer (src/native3d/fireflies.rs, shaders/native3d/clearing.wgsl)
// into the scene target before the scene pass. This file only names it:
// fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
