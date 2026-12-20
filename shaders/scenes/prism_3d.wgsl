// @native prism
// @title Prism 3D
// @bloom 0.6
// A cage of 96 lasers twists between six formations over a wet floor, tightening in a build and opening on the drop.
// Drawn by Trippin's own 3D renderer (src/native3d/prism.rs, shaders/native3d/stage.wgsl)
// into the scene target before the scene pass. This file only names it:
// fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
