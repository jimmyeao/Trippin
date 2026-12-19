// @native bubbles
// @title Bubbles 3D
// @bloom 0.6
// Soap bubbles rise through a dark studio, stretching with the bass and bursting into droplets.
// Drawn by Trippin's own 3D renderer (src/native3d/bubbles.rs, shaders/native3d/bubbles.wgsl)
// into the scene target before the scene pass. This file only names it:
// fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
