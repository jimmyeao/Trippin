// @native chains
// @title Chains 3D
// @bloom 0.6
// Chains, native: steel chains and barbed wire hanging in front of red light bars, kicked into swinging on every beat, a white level-meter bar across the front.
// Drawn by Trippin's own 3D renderer (src/native3d/chains.rs, shaders/native3d/lit.wgsl)
// into the scene target before the scene pass; a port of the Unity show unity_chains.
// This file only names it: fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
