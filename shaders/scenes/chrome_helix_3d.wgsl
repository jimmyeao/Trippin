// @native chrome_helix
// @title Chrome Helix 3D
// @bloom 0.6
// Chrome helix, native: a ribbon of chrome slats twisting along a slow curve through the dark, the bass winding the twist tighter and a comet of light running down it on every beat.
// Drawn by Trippin's own 3D renderer (src/native3d/chrome_helix.rs, shaders/native3d/lit.wgsl)
// into the scene target before the scene pass; a port of the Unity show unity_chrome_helix.
// This file only names it: fs_main is not drawn for @native scenes.

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
