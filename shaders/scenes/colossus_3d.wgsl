// @native colossus
// @title Colossus 3D
// @bloom 0.6
// A giant android dances above a wet plaza as kick waves climb its armour and cross the skyline.
// Drawn by Trippin's own 3D renderer (src/native3d/colossus.rs, shaders/native3d/colossus.wgsl)
// into the scene target before the scene pass. This file only names it:
// fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
