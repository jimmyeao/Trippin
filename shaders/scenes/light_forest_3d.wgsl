// @native light_forest
// @title Light Forest 3D
// @bloom 0.6
// Light forest, native: walking slowly through a forest of vertical light tubes hung among steel poles over a black mirror floor, each tube's lit length following the spectrum and a wave of light running through the rows on every beat.
// Drawn by Trippin's own 3D renderer (src/native3d/light_forest.rs, shaders/native3d/lit.wgsl)
// into the scene target before the scene pass; a port of the Unity show unity_light_forest.
// This file only names it: fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
