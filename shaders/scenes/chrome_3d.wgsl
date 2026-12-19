// @native chrome
// @title Chrome 3D
// @bloom 0.6
// @heavy
// Liquid chrome spheres merge under studio lights and reflect a neon showroom.
// Drawn by Trippin's own 3D renderer (src/native3d/chrome.rs, shaders/native3d/chrome.wgsl)
// into the scene target before the scene pass. This file only names it:
// fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
