// @native tunnel
// @title Tunnel 3D
// @bloom 0.6
// A flight down a curved sci-fi corridor lined with spectrum panels and glowing ribs.
// Drawn by Trippin's own 3D renderer (src/native3d/tunnel.rs, shaders/native3d/tunnel.wgsl)
// into the scene target before the scene pass. This file only names it:
// fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
